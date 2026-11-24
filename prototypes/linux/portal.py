#!/usr/bin/env python3
# SPDX-License-Identifier: MIT
"""Discover portal interfaces or explicitly request a compositor color picker."""
import argparse
import secrets
import sys

import gi

gi.require_version("Gio", "2.0")
from gi.repository import Gio, GLib

SERVICE = "org.freedesktop.portal.Desktop"
OBJECT = "/org/freedesktop/portal/desktop"
PREFIX = "org.freedesktop.portal."
INTERFACES = ("GlobalShortcuts", "Screenshot", "ScreenCast", "Inhibit")


def call(connection, path, interface, method, arguments=None, milliseconds=3000):
    return connection.call_sync(
        SERVICE, path, interface, method, arguments, None,
        Gio.DBusCallFlags.NONE, milliseconds, None
    )


def available(connection):
    for name in INTERFACES:
        try:
            result = call(connection, OBJECT, "org.freedesktop.DBus.Properties", "Get",
                          GLib.Variant("(ss)", (PREFIX + name, "version")))
            print(f"{name}: advertised version={result.unpack()[0]}")
        except GLib.Error as error:
            reason = Gio.DBusError.get_remote_error(error) or error.domain
            print(f"{name}: unavailable ({reason})")


def pick_color(connection):
    token = "stage0_" + secrets.token_hex(8)
    sender = connection.get_unique_name()[1:].replace(".", "_")
    expected = f"{OBJECT}/request/{sender}/{token}"
    loop = GLib.MainLoop()
    response = []

    def receive(_connection, _sender, _path, _interface, _signal, arguments):
        response.append(arguments.unpack())
        loop.quit()

    def timeout():
        response.append(None)
        loop.quit()
        return GLib.SOURCE_CONTINUE

    # Subscribe before the method call to avoid losing a fast D-Bus response.
    subscription = connection.signal_subscribe(
        SERVICE, PREFIX + "Request", "Response", expected, None,
        Gio.DBusSignalFlags.NONE, receive,
    )
    timer = GLib.timeout_add_seconds(20, timeout)
    request = expected
    try:
        (request,) = call(connection, OBJECT, PREFIX + "Screenshot", "PickColor",
                          GLib.Variant("(sa{sv})", ("", {"handle_token": GLib.Variant("s", token)}))).unpack()
        if request != expected:
            print("unavailable: unexpected portal request path", file=sys.stderr)
            return 2
        loop.run()
        if response[0] is None:
            print("unavailable: color picker timed out", file=sys.stderr)
            return 2
        code, values = response[0]
        if code != 0 or "color" not in values:
            print(f"unavailable: no color selected (portal response {code})", file=sys.stderr)
            return 2
        color = values["color"]
        if not isinstance(color, tuple) or len(color) != 3 or any(
            not isinstance(component, float) or not 0.0 <= component <= 1.0 for component in color
        ):
            print("unavailable: invalid portal color response", file=sys.stderr)
            return 2
        red, green, blue = color
        print(f"portal sRGB {red:.4f} {green:.4f} {blue:.4f}")
        return 0
    finally:
        GLib.source_remove(timer)
        connection.signal_unsubscribe(subscription)
        if not response or response[0] is None:
            try:
                call(connection, request, PREFIX + "Request", "Close", milliseconds=500)
            except GLib.Error:
                pass


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=("availability", "pick-color"))
    args = parser.parse_args()
    try:
        connection = Gio.bus_get_sync(Gio.BusType.SESSION, None)
        if args.mode == "pick-color":
            return pick_color(connection)
        available(connection)
        return 0
    except GLib.Error as error:
        print(f"unavailable: {error.message}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
