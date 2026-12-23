"""A release server for a test, on this computer alone: python3 serve.py FOLDER [PORT].

Answers ranges, as the real one does. A file named FOLDER/slow holds how many bytes a
second it may give, and FOLDER/asked lists what was asked for and from which byte.
"""
import http.server
import pathlib
import re
import sys
import time

ROOT = pathlib.Path(sys.argv[1]).resolve()


class Files(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        path = (ROOT / self.path.split("?")[0].lstrip("/")).resolve()
        if ROOT not in path.parents or not path.is_file():
            self.send_error(404)
            return
        size = path.stat().st_size
        asked = re.fullmatch(r"bytes=(\d+)-(\d*)", self.headers.get("Range", ""))
        first = int(asked[1]) if asked else 0
        last = min(int(asked[2]), size - 1) if asked and asked[2] else size - 1
        with (ROOT / "asked").open("a") as log:
            log.write(f"{self.path} {first}\n")
        if first >= size and size:
            self.send_error(416)
            return
        self.send_response(206 if asked else 200)
        if asked:
            self.send_header("Content-Range", f"bytes {first}-{last}/{size}")
        self.send_header("Content-Length", str(last - first + 1))
        self.end_headers()
        with path.open("rb") as f:
            f.seek(first)
            left = last - first + 1
            while left > 0:
                slow = ROOT / "slow"
                rate = int(slow.read_text()) if slow.exists() else 0
                part = f.read(min(left, rate // 10 or 1 << 20))
                if not part:
                    return
                self.wfile.write(part)
                left -= len(part)
                if rate:
                    time.sleep(0.1)

    def log_message(self, *_):
        pass


if __name__ == "__main__":
    port = int(sys.argv[2]) if len(sys.argv) > 2 else 8333
    http.server.ThreadingHTTPServer(("127.0.0.1", port), Files).serve_forever()
