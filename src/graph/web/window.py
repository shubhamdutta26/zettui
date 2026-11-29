"""Native GTK3 window with an ephemeral WebKitGTK context. HTML arrives on stdin."""
import hashlib
import json
import math
import os
from pathlib import Path
import sys
import tempfile

# Optional, bounded cache. An exact topology match is required; no titles,
# paths, text or links are written to disk. Bump the version for layout changes.
CACHE_VERSION = 1
CACHE_LIMIT = 2 * 1024 * 1024
MAX_NODES = 12000


def cache_path():
    base = Path(os.environ.get("XDG_CACHE_HOME") or Path.home() / ".cache")
    return base / "zettui" / "graph-layout.json"


def graph_signature(page):
    start = '<script id="payload" type="application/json">'
    payload = json.loads(page.split(start, 1)[1].split("</script>", 1)[0])
    topology = [CACHE_VERSION, [n["path"] for n in payload["nodes"]], payload["edges"]]
    key = hashlib.sha256(json.dumps(topology, separators=(",", ":"), ensure_ascii=True).encode()).hexdigest()
    return key, len(payload["nodes"])


def valid_positions(positions, count):
    return (0 <= count <= MAX_NODES and isinstance(positions, list) and len(positions) == count
            and all(isinstance(p, list) and len(p) == 2
                    and all(type(v) in (int, float) and abs(v) <= 1e7 and math.isfinite(v) for v in p)
                    for p in positions))


def load_layout(key, count):
    try:
        with cache_path().open("rb") as f:
            raw = f.read(CACHE_LIMIT + 1)
        if len(raw) > CACHE_LIMIT:
            return None
        record = json.loads(raw)
        if isinstance(record, dict) and record.get("key") == key and valid_positions(record.get("positions"), count):
            return record["positions"]
    except (OSError, ValueError, TypeError, RuntimeError):
        pass
    return None


def store_layout(key, count, positions):
    if not valid_positions(positions, count):
        return
    temporary = None
    try:
        path = cache_path()
        path.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
        # NamedTemporaryFile is private (0600); replace atomically.
        with tempfile.NamedTemporaryFile(mode="w", encoding="utf-8", dir=path.parent, delete=False) as f:
            temporary = f.name
            json.dump({"key": key, "positions": positions}, f, separators=(",", ":"), allow_nan=False)
        os.replace(temporary, path)
    except (OSError, ValueError, TypeError, RuntimeError):
        pass
    finally:
        if temporary is not None:
            try:
                os.unlink(temporary)
            except OSError:
                pass


def main():
    try:
        analytics = sys.argv[1:] == ["analytics"]
        page = json.loads(sys.stdin.readline()) if analytics else sys.stdin.read()
        # Cache failure must not prevent the knowledge graph from opening.
        key, count, cached = None, 0, None
        if not analytics:
            try:
                key, count = graph_signature(page)
                cached = load_layout(key, count)
            except (ValueError, TypeError, KeyError, IndexError, RuntimeError):
                pass
            marker = '<script id="layout-cache" type="application/json">__ZETTUI_LAYOUT_CACHE__</script>'
            page = page.replace(marker, '<script id="layout-cache" type="application/json">' + json.dumps(cached, separators=(",", ":")) + '</script>', 1)
        import gi
        gi.require_version("Gdk", "3.0")
        gi.require_version("Gtk", "3.0")
        gi.require_version("WebKit2", "4.1")
        from gi.repository import GLib
        GLib.set_prgname("zettui-analytics" if analytics else "zettui-graph")
        from gi.repository import Gdk, Gtk, WebKit2
        if not Gtk.init_check()[0]:
            raise RuntimeError("No graphical desktop session is available")
        window = Gtk.Window(title="Zettui — Writing Analytics" if analytics else "Zettui — Knowledge Graph")
        window.set_role("zettui-writing-analytics" if analytics else "zettui-knowledge-graph")
        # Size is a request; tiling Wayland compositors may override it.
        window.set_default_size(900, 900)
        window.set_position(Gtk.WindowPosition.CENTER)
        context = WebKit2.WebContext.new_ephemeral()
        view = WebKit2.WebView.new_with_context(context)
        view.get_settings().set_enable_javascript(True)
        manager = view.get_user_content_manager()
        if analytics:
            import threading

            def on_action(_manager, result):
                value = result.get_js_value()
                if not value.is_string():
                    return
                action = value.to_string()
                if action == "CLOSE":
                    window.close()
                elif action in ("REFRESH", "THEME"):
                    print(action, flush=True)

            manager.connect("script-message-received::analyticsAction", on_action)
            if not manager.register_script_message_handler("analyticsAction"):
                raise RuntimeError("Cannot register analytics action handler")

            def apply_update(data):
                # Encode twice: the JS argument is a string, not executable input.
                view.run_javascript("window.updateAnalytics(JSON.parse(" + json.dumps(data) + "))", None, None, None)
                return False

            def read_updates():
                # Avoid a daemon holding Python's buffered stdin lock on exit.
                pending = bytearray()
                while True:
                    chunk = os.read(sys.stdin.fileno(), 65536)
                    if not chunk:
                        break
                    pending.extend(chunk)
                    while b"\n" in pending:
                        line, _, rest = pending.partition(b"\n")
                        pending = rest
                        GLib.idle_add(apply_update, line.decode("utf-8"))
                GLib.idle_add(window.close)

            # Start after the initial page is loaded, so the JS receiver exists.
            def on_loaded(_view, event):
                if event == WebKit2.LoadEvent.FINISHED and reader.ident is None:
                    reader.start()

            reader = threading.Thread(target=read_updates, daemon=True)
            view.connect("load-changed", on_loaded)
        else:
            selection_sent = False

            def on_open_note(_manager, result):
                nonlocal selection_sent
                value = result.get_js_value()
                if selection_sent or not value.is_string():
                    return
                node_id = value.to_string()
                if not node_id or len(node_id) > 20 or not node_id.isascii() or not node_id.isdecimal():
                    return
                selection_sent = True
                print("OPEN " + node_id, flush=True)
                window.close()

            manager.connect("script-message-received::openNote", on_open_note)
            if not manager.register_script_message_handler("openNote"):
                raise RuntimeError("Cannot register graph selection handler")

            def on_save_layout(_manager, result):
                if key is None:
                    return
                try:
                    value = result.get_js_value()
                    if not value.is_string():
                        return
                    raw = value.to_string()
                    if len(raw) <= CACHE_LIMIT:
                        store_layout(key, count, json.loads(raw))
                except (ValueError, TypeError, OSError, RecursionError):
                    pass

            manager.connect("script-message-received::saveLayout", on_save_layout)
            # Failure to register the optional cache bridge is nonfatal.
            manager.register_script_message_handler("saveLayout")

        def on_key(_window, event):
            if event.keyval == Gdk.KEY_Escape or (analytics and event.keyval in (Gdk.KEY_q, Gdk.KEY_F10) and not event.state & (Gdk.ModifierType.CONTROL_MASK | Gdk.ModifierType.MOD1_MASK)):
                window.close()
                return True
            return False
        window.connect("key-press-event", on_key)
        window.connect("destroy", Gtk.main_quit)
        window.add(view)
        view.load_html(page, None)
        window.show_all()
        print("READY", flush=True)
        Gtk.main()
    except Exception as exc:
        print("GTK/WebKit launcher: " + str(exc).replace("\n", " "), flush=True)
        sys.exit(1)


if __name__ == "__main__":
    main()
