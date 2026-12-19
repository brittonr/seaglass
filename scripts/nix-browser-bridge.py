#!/usr/bin/env python3
"""Serve the existing browser driver's HTTP protocol with a sandbox-local Firefox."""

import argparse
from http.server import BaseHTTPRequestHandler, HTTPServer
import json
import os
import signal
import sys
import traceback
from urllib.parse import urlsplit

from selenium import webdriver
from selenium.webdriver.common.action_chains import ActionChains
from selenium.webdriver.common.actions.wheel_input import ScrollOrigin
from selenium.webdriver.common.keys import Keys
from selenium.webdriver.firefox.options import Options
from selenium.webdriver.firefox.service import Service


WIDTH = 1280
HEIGHT = 800


def key_value(key):
    names = {
        "enter": Keys.ENTER,
        "escape": Keys.ESCAPE,
        "esc": Keys.ESCAPE,
        "tab": Keys.TAB,
        "backspace": Keys.BACKSPACE,
        "delete": Keys.DELETE,
        "arrowup": Keys.ARROW_UP,
        "arrowdown": Keys.ARROW_DOWN,
        "arrowleft": Keys.ARROW_LEFT,
        "arrowright": Keys.ARROW_RIGHT,
        " ": Keys.SPACE,
    }
    return names.get(key.lower(), key)


def modifier_value(key):
    names = {
        "ctrl": Keys.CONTROL,
        "control": Keys.CONTROL,
        "cmd": Keys.META,
        "meta": Keys.META,
        "shift": Keys.SHIFT,
        "alt": Keys.ALT,
    }
    try:
        return names[key.lower()]
    except KeyError as error:
        raise ValueError(f"unsupported modifier: {key}") from error


class BrowserBridge:
    def __init__(self, driver):
        self.driver = driver
        self.guardian = driver.current_window_handle
        self.tabs = {}
        self.owners = {}
        self.sequence = 0
        self.set_viewport()

    def set_viewport(self):
        self.driver.set_window_size(WIDTH, HEIGHT)
        for _ in range(2):
            actual = self.driver.execute_script("return [window.innerWidth, window.innerHeight]")
            if actual == [WIDTH, HEIGHT]:
                return
            outer = self.driver.get_window_size()
            self.driver.set_window_size(
                outer["width"] + WIDTH - actual[0],
                outer["height"] + HEIGHT - actual[1],
            )
        actual = self.driver.execute_script("return [window.innerWidth, window.innerHeight]")
        if actual != [WIDTH, HEIGHT]:
            raise RuntimeError(f"browser viewport {actual} != {[WIDTH, HEIGHT]}")

    def select(self, tab_id):
        handle = self.tabs.get(tab_id)
        if handle is None:
            raise KeyError(f"tab {tab_id} not found")
        self.driver.switch_to.window(handle)

    def close(self, tab_id):
        handle = self.tabs.pop(tab_id, None)
        self.owners.pop(tab_id, None)
        if handle is not None:
            self.driver.switch_to.window(handle)
            self.driver.close()
            self.driver.switch_to.window(self.guardian)

    def reclaim_exited_owners(self):
        for tab_id, pid in list(self.owners.items()):
            try:
                os.kill(pid, 0)
            except ProcessLookupError:
                self.close(tab_id)
            except PermissionError:
                pass

    def record_console(self):
        self.driver.execute_script("""
            window.__seaglassConsole = [];
            for (const level of ['log', 'warn', 'error']) {
                const original = console[level];
                console[level] = function (...args) {
                    const entries = window.__seaglassConsole;
                    if (entries.length === 1000) entries.shift();
                    entries.push({level, text: args.map(String).join(' ')});
                    return original.apply(this, args);
                };
            }
        """)

    def create(self, url, owner_pid):
        self.reclaim_exited_owners()
        self.driver.switch_to.window(self.guardian)
        self.driver.switch_to.new_window("tab")
        self.sequence += 1
        tab_id = f"seaglass-nix-{self.sequence}"
        self.tabs[tab_id] = self.driver.current_window_handle
        if owner_pid > 0:
            self.owners[tab_id] = owner_pid
        try:
            self.driver.get(url)
            self.record_console()
        except Exception:
            self.close(tab_id)
            raise
        return {"id": tab_id}

    def press(self, key):
        parts = key.split("+")
        if len(parts) == 1:
            self.driver.switch_to.active_element.send_keys(key_value(key))
            return
        modifiers = [modifier_value(part) for part in parts[:-1]]
        actions = ActionChains(self.driver)
        for modifier in modifiers:
            actions.key_down(modifier)
        actions.send_keys(key_value(parts[-1]))
        for modifier in reversed(modifiers):
            actions.key_up(modifier)
        actions.perform()

    def pointer(self, operation, x, y):
        action = ActionChains(self.driver)
        pointer = action.w3c_actions.pointer_action
        pointer.move_to_location(x, y)
        if operation == "click":
            pointer.click()
        elif operation == "down":
            pointer.pointer_down()
        elif operation == "up":
            pointer.pointer_up()
        elif operation != "move":
            raise ValueError(f"unknown pointer action: {operation}")
        action.perform()

    def handle(self, method, path, body, owner_pid):
        parts = [part for part in urlsplit(path).path.split("/") if part]
        if parts[:2] != ["v1", "tabs"]:
            raise KeyError("unknown route")
        if len(parts) == 2:
            if method == "GET":
                self.driver.window_handles  # Fail health checks if the browser has died.
                return {"tabs": list(self.tabs)}
            if method != "POST" or not isinstance(body.get("url"), str):
                raise ValueError("url is required")
            return self.create(body["url"], owner_pid)
        if method != "POST":
            raise KeyError("unknown operation")
        tab_id = parts[2]
        self.select(tab_id)
        operation = "/".join(parts[3:])
        if operation == "close":
            self.close(tab_id)
            return {"ok": True}
        if operation == "navigate":
            self.driver.get(body["url"])
            self.record_console()
            return {"ok": True}
        if operation in ("click", "mouse/down", "mouse/move", "mouse/up"):
            self.pointer(operation.split("/")[-1], body["x"], body["y"])
            if operation == "click" and body.get("screenshot", {}).get("format"):
                return {"screenshot": {"data": self.driver.get_screenshot_as_base64()}}
            return {"ok": True}
        if operation == "type":
            self.driver.switch_to.active_element.send_keys(body["text"])
            return {"ok": True}
        if operation == "keyboard/press":
            self.press(body["key"])
            return {"ok": True}
        if operation == "batch":
            self.press("Control+a")
            self.driver.switch_to.active_element.send_keys(body["text"])
            return {"ok": True}
        if operation == "scroll":
            action = ActionChains(self.driver)
            action.w3c_actions.pointer_action.move_to_location(body["x"], body["y"])
            action.scroll_from_origin(
                ScrollOrigin.from_viewport(body["x"], body["y"]), 0, body["delta_y"]
            )
            action.perform()
            return {"ok": True}
        if operation == "screenshot":
            return {"screenshot": {"data": self.driver.get_screenshot_as_base64()}}
        if operation == "text":
            text = self.driver.execute_script("""
                if (arguments[0]) {
                    return [...document.querySelectorAll(arguments[0])]
                        .map(el => el.textContent ?? '').join(' ');
                }
                return document.body.innerText;
            """, body.get("selector"))
            return {"text": text}
        if operation == "execute":
            value = self.driver.execute_script("return eval(arguments[0])", body["script"])
            return {"result": {"value": value}}
        if operation == "console":
            entries = self.driver.execute_script("""
                const entries = window.__seaglassConsole ?? [];
                window.__seaglassConsole = [];
                return entries;
            """)
            return {"entries": entries}
        raise KeyError(f"unknown operation: {operation}")


class Handler(BaseHTTPRequestHandler):
    bridge = None
    errors = None

    def reply(self, status, payload):
        encoded = json.dumps(payload).encode("utf-8")
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(encoded)))
        self.end_headers()
        self.wfile.write(encoded)

    def dispatch(self, method):
        try:
            size = int(self.headers.get("Content-Length", "0"))
            body = json.loads(self.rfile.read(size)) if method == "POST" else {}
            owner_pid = int(self.headers.get("x-seaglass-owner-pid", "0"))
            self.reply(200, self.bridge.handle(method, self.path, body, owner_pid))
        except (KeyError, ValueError, TypeError) as error:
            self.reply(404 if isinstance(error, KeyError) else 400, {"error": str(error)})
        except Exception as error:
            detail = traceback.format_exc()
            print(detail, file=sys.stderr, flush=True)
            with open(self.errors, "a", encoding="utf-8") as log:
                log.write(detail)
            self.reply(502, {"error": str(error)})

    def do_GET(self):
        self.dispatch("GET")

    def do_POST(self):
        self.dispatch("POST")

    def log_message(self, format, *args):
        print(format % args, file=sys.stderr, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--geckodriver", required=True)
    parser.add_argument("--firefox", required=True)
    parser.add_argument("--errors", required=True)
    args = parser.parse_args()
    options = Options()
    options.binary_location = args.firefox
    options.add_argument("-headless")
    driver = webdriver.Firefox(service=Service(executable_path=args.geckodriver), options=options)
    driver.set_page_load_timeout(45)
    try:
        Handler.bridge = BrowserBridge(driver)
        Handler.errors = args.errors
        signal.signal(signal.SIGTERM, lambda _signal, _frame: sys.exit(0))
        with HTTPServer(("127.0.0.1", 8234), Handler) as server:
            print("Sandbox Firefox bridge ready at http://127.0.0.1:8234/v1", flush=True)
            server.serve_forever()
    finally:
        driver.quit()


if __name__ == "__main__":
    main()
