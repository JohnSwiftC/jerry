import json
import re
import subprocess
import sys
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

ROOT = Path(__file__).parent
ENGINE = ROOT / "target" / "release" / ("jerry.exe" if sys.platform == "win32" else "jerry")
MODEL = sys.argv[1] if len(sys.argv) > 1 else str(ROOT / "model.txt")
PORT = 8000
MOVE = re.compile(r"^[a-h][1-8][a-h][1-8][qrbn]?$")
LIMIT = re.compile(r"^[0-9]{1,6}(ms)?$")
FEN = re.compile(r"^[pnbrqkPNBRQK1-8/]+ [wb] (-|[KQkq]+) (-|[a-h][36]) \d+ \d+$")


def start_words(fen):
    fields = str(fen or "").split()
    if not fields:
        return []
    fields += ["0", "1"][max(0, len(fields) - 4):] if len(fields) in (4, 5) else []
    fen = " ".join(fields)
    if not FEN.match(fen):
        raise ValueError("that does not look like a FEN position")
    return ["fen", *fields]


process = None


def engine(*words):
    global process
    if process is None or process.poll() is not None:
        process = subprocess.Popen(
            [str(ENGINE), "serve", MODEL], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1
        )

    process.stdin.write(" ".join(words) + "\n")
    process.stdin.flush()

    lines = []
    while True:
        line = process.stdout.readline()
        if not line:
            raise ValueError("engine stopped")
        line = line.rstrip("\n")
        if line == "done":
            break
        if line.startswith("error "):
            error = line[len("error "):]
            while process.stdout.readline().rstrip("\n") != "done":
                pass
            raise ValueError(error)
        lines.append(line)
    return lines


def state(start, moves):
    fields = dict(line.split(" ", 1) if " " in line else (line, "") for line in engine("state", *start, *moves))
    return {
        "moves": moves,
        "board": fields["board"],
        "turn": fields["turn"].lower(),
        "status": fields["status"],
        "check": fields["check"] == "true",
        "legal": fields["legal"].split(),
    }


def play(start, moves, limit, reply):
    current = state(start, moves)
    if not reply or current["status"] != "playing":
        return current

    _, move, score = engine("best", limit, *start, *moves)[0].split()
    after = state(start, moves + [move])
    after["engine_move"] = move
    after["engine_score"] = float(score)
    return after


class Handler(BaseHTTPRequestHandler):
    def send(self, code, body, content_type):
        data = body.encode()
        self.send_response(code)
        self.send_header("Content-Type", content_type)
        self.send_header("Content-Length", str(len(data)))
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        self.send(200, (ROOT / "play.html").read_text(encoding="utf-8"), "text/html; charset=utf-8")

    def do_POST(self):
        try:
            request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            moves = [str(move) for move in request["moves"]]
            limit = str(request.get("limit", "4")).strip()
            if not LIMIT.match(limit):
                raise ValueError("limit must be a depth like 6 or a time like 500ms")
            if not all(MOVE.match(move) for move in moves):
                raise ValueError("bad move")
            start = start_words(request.get("fen"))
            self.send(200, json.dumps(play(start, moves, limit, bool(request.get("reply")))), "application/json")
        except (ValueError, KeyError, TypeError) as error:
            self.send(400, json.dumps({"error": str(error)}), "application/json")


if __name__ == "__main__":
    subprocess.run(["cargo", "build", "--release"], cwd=ROOT, check=True)
    engine("state")
    print(f"model {MODEL}")
    print(f"http://localhost:{PORT}")
    HTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
