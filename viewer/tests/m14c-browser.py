"""Read the synthetic M14c exports in a local production viewer using ChromeDriver."""

import json
import subprocess
import sys
import tempfile
import time
from pathlib import Path
from urllib.error import URLError
from urllib.parse import urlsplit
from urllib.request import Request, urlopen
from runpy import run_path

tree_memory = run_path(str(Path(__file__).resolve().parents[2] / 'scripts/fixtures/process-memory.py'))['tree_memory']


def driver_request(path, data=None, method=None):
    body = None if data is None else json.dumps(data).encode()
    request = Request(f"http://127.0.0.1:9515{path}", body,
                      {"Content-Type": "application/json"}, method=method)
    with urlopen(request, timeout=30) as response:
        return json.load(response)["value"]


def eventually(check):
    end = time.monotonic() + 20
    while time.monotonic() < end:
        try:
            if check():
                return
        except URLError:
            pass
        time.sleep(0.15)
    raise AssertionError("The expected browser state did not appear")


def verify(directory, workload=False):
    revision = 6736 if workload else 111
    workbook = directory / "exports/good-luck-footwear.xlsx"
    snapshots = list((directory / "backups").glob(f"erp-v0022-r{revision}-*.sqlite3"))
    assert workbook.is_file() and len(snapshots) == 1
    with tempfile.TemporaryDirectory(prefix="glf-m14c-chromium-") as profile:
        with subprocess.Popen(["chromedriver", "--port=9515"], stdout=subprocess.DEVNULL) as driver:
            try:
                eventually(lambda: driver_request("/status")["ready"])
                session = driver_request("/session", {"capabilities": {"alwaysMatch": {
                    "browserName": "chrome", "goog:loggingPrefs": {"performance": "ALL"},
                    "goog:chromeOptions": {"args": [
                        "--headless", "--window-size=1440,900", "--disable-background-networking",
                        "--disable-component-update", "--no-first-run", f"--user-data-dir={profile}",
                    ]},
                }}})["sessionId"]
                prefix = f"/session/{session}"

                def run(script, *args):
                    return driver_request(prefix + "/execute/sync", {"script": script, "args": args})

                def pick_file(label, file):
                    element, = driver_request(prefix + "/elements", {
                        "using": "css selector", "value": f'input[aria-label="{label}"]',
                    })
                    element_id = next(iter(element.values()))
                    driver_request(prefix + f"/element/{element_id}/value", {"text": str(file)})

                def page_has(*messages):
                    return run("return arguments[0].every(text => document.body.innerText.includes(text))", messages)

                def click_button(label):
                    assert run("""
                      const button = [...document.querySelectorAll('button')].find(node => node.textContent.trim() === arguments[0]);
                      if (!button) return false;
                      button.click(); return true;
                    """, label), label

                driver_request(prefix + "/url", {"url": "http://127.0.0.1:4174"})
                eventually(lambda: page_has("Open an ERP export", "Offline reopening is ready on this browser."))
                for label, file, source in [("Excel workbook", workbook, "Excel"),
                                            ("Replace ERP export", snapshots[0], "SQLite")]:
                    start = time.monotonic()
                    memory = [0]
                    pick_file(label, file)
                    def loaded():
                        memory[0] = max(memory[0], tree_memory(str(driver.pid)))
                        return page_has(f"{source} · Revision {revision}")
                    eventually(loaded)
                    print(f"{source} revision {revision}: {time.monotonic() - start:.2f} s, {file.stat().st_size} bytes, sampled tree PSS {memory[0] / 1024:.1f} MiB")
                    if workload:
                        eventually(lambda: page_has('NPR 19,201.00'))
                        continue
                    click_button("Reports")
                    click_button("Correction history")
                    eventually(lambda: page_has("NPR 95.00 credit", "NPR 64.00 cost per pair",
                                                "NPR 50.00", "D-83/0005", "P-83/0005"))
                    print(f"Chromium rendered corrected receipt, return, refund and dispatch history from {source}")
                storage = driver_request(prefix + "/execute/async", {"args": [], "script": """
                  const done = arguments[0];
                  Promise.all([indexedDB.databases(), caches.keys()]).then(async ([dbs, keys]) => {
                    const urls = (await Promise.all(keys.map(async (key) =>
                      (await (await caches.open(key)).keys()).map(req => req.url)))).flat();
                    done({ dbs, urls, local: Object.keys(localStorage), session: Object.keys(sessionStorage) });
                  }, error => done({ error: String(error) }));
                """})
                assert storage["dbs"] == [] and storage["session"] == []
                assert storage["local"] in ([], ["glf-viewer-theme"]), storage["local"]
                assert storage["urls"], 'The offline asset cache is empty'
                assert all(url.startswith("http://127.0.0.1:4174/") and
                           not url.endswith(("xlsx", "sqlite3")) for url in storage["urls"])
                entries = driver_request(prefix + "/se/log", {"type": "performance"})
                requests = [event['params']['request'] for entry in entries
                            if (event := json.loads(entry['message'])['message'])['method'] == 'Network.requestWillBeSent']
                network = [request for request in requests if urlsplit(request['url']).scheme in ('http', 'https', 'ws', 'wss')]
                origins = {(urlsplit(request['url']).scheme, urlsplit(request['url']).netloc) for request in network}
                assert origins == {('http', '127.0.0.1:4174')}, origins
                assert all(request['method'] == 'GET' and not request.get('hasPostData', False) for request in network)
                print(f"Browser verified {len(network)} GET requests for local application assets and {len(storage['urls'])} asset cache entries")
                if not workload:
                    driver_request(prefix + "/goog/cdp/execute", {
                        "cmd": "Network.emulateNetworkConditions", "params": {
                            "offline": True, "latency": 0,
                            "downloadThroughput": -1, "uploadThroughput": -1,
                        },
                    })
                    driver_request(prefix + "/refresh", {})
                    eventually(lambda: page_has("Open an ERP export"))
                    pick_file("Excel workbook", workbook)
                    eventually(lambda: page_has(f"Excel · Revision {revision}"))
                    pick_file("Replace ERP export", snapshots[0])
                    eventually(lambda: page_has(f"SQLite · Revision {revision}"))
                    print('Chromium reopened from the asset cache and imported both correction formats offline')
                driver_request(prefix, method="DELETE")
            finally:
                driver.terminate()


if __name__ == "__main__":
    verify(Path(sys.argv[1]).resolve(), '--workload' in sys.argv[2:])
