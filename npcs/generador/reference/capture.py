# /// script
# dependencies = ["playwright"]
# ///
"""Render the 50 faces in faces.json with the JavaScript original.

Usage: uv run reference/capture.py [--source path/to/face-generator] [--output dir] [--part 1/4]
"""

import argparse
import base64
import functools
import http.server
import json
import threading
from pathlib import Path

from playwright.sync_api import sync_playwright

HERE = Path(__file__).resolve().parent
RENDER = """
async (code) => {
  const { parseFaceCode } = await import('./src/face-model.js');
  const { renderPortrait } = await import('./src/render-router.js');
  if (!window.referenceCanvas) {
    window.referenceCanvas = document.createElement('canvas');
    referenceCanvas.width = referenceCanvas.height = 512;
    document.body.append(referenceCanvas);
  }
  await renderPortrait(referenceCanvas, parseFaceCode(code), {
    expressionMode: 'auto', camera: { yaw: 0.38, pitch: -0.06, distance: 1 },
  });
  return referenceCanvas.toDataURL('image/png');
}
"""


class QuietHandler(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, default=Path("/mnt/dev/face-generator"))
    parser.add_argument("--output", type=Path, default=HERE / "images")
    parser.add_argument("--chromium", default="/usr/bin/chromium")
    parser.add_argument("--part", default="1/1", help="render only part N of M, e.g. 2/4")
    args = parser.parse_args()
    part, parts = map(int, args.part.split("/"))
    args.output.mkdir(parents=True, exist_ok=True)
    faces = json.loads((HERE / "faces.json").read_text())[part - 1 :: parts]

    handler = functools.partial(QuietHandler, directory=str(args.source.resolve()))
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    with sync_playwright() as playwright:
        # Software rendering keeps the images independent of the local GPU.
        browser = playwright.chromium.launch(
            executable_path=args.chromium,
            args=["--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"],
        )
        page = browser.new_page()
        page.goto(f"http://127.0.0.1:{server.server_port}/index.module.html")
        page.wait_for_load_state("networkidle")
        for face in faces:
            data = page.evaluate(RENDER, face["code"])
            (args.output / f"{face['id']}.png").write_bytes(base64.b64decode(data.split(",", 1)[1]))
            print(face["id"], flush=True)
        browser.close()
    server.shutdown()


if __name__ == "__main__":
    main()
