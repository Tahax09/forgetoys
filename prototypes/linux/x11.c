/* SPDX-License-Identifier: MIT */
#include <X11/Xatom.h>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/keysym.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static int protocol_error;

static int record_error(Display *display, XErrorEvent *event)
{
    (void)display;
    protocol_error = event->error_code;
    return 0;
}

static int window_list_contains(Display *display, Window root, Atom list, Window fixture)
{
    Atom actual_type;
    int format;
    unsigned long count, remaining;
    unsigned char *data = NULL;
    int found = 0;
    int result = XGetWindowProperty(display, root, list, 0, 4096, False, XA_WINDOW,
                                    &actual_type, &format, &count, &remaining, &data);
    if (result == Success && actual_type == XA_WINDOW && format == 32 && remaining == 0) {
        Window *windows = (Window *)data;
        for (unsigned long i = 0; i < count; ++i) {
            if (windows[i] == fixture) found = 1;
        }
    }
    if (data) XFree(data);
    return found;
}

static int test_shortcut(Display *display, Window root)
{
    KeyCode key = XKeysymToKeycode(display, XK_F8);
    if (!key) return 2;

    unsigned int modifiers = ControlMask | Mod1Mask | ShiftMask;
    XGrabKey(display, key, modifiers, root, False, GrabModeAsync, GrabModeAsync);
    XSync(display, False);
    if (protocol_error) {
        fprintf(stderr, "XGrabKey error=%d\n", protocol_error);
        return 2;
    }
    XUngrabKey(display, key, modifiers, root);
    XSync(display, False);
    if (protocol_error) return 1;
    puts("X11 shortcut registered and released");
    return 0;
}

static int test_window(Display *display, Window root, Window fixture)
{
    Atom list = XInternAtom(display, "_NET_CLIENT_LIST", True);
    if (list == None) return 2;

    for (int attempt = 0; attempt < 50; ++attempt) {
        if (window_list_contains(display, root, list, fixture)) break;
        if (attempt == 49) return 2;
        usleep(20000);
    }

    XWindowAttributes before, after;
    if (!XGetWindowAttributes(display, fixture, &before)) return 1;
    XResizeWindow(display, fixture, (unsigned int)before.width + 16, (unsigned int)before.height);
    XSync(display, False);
    for (int attempt = 0; attempt < 50; ++attempt) {
        if (!XGetWindowAttributes(display, fixture, &after)) return 1;
        if (after.width == before.width + 16) {
            puts("X11 EWMH fixture enumerated and resized");
            return 0;
        }
        usleep(20000);
    }
    return 2;
}

static int test_pixel(Display *display, Window fixture, Colormap map)
{
    XColor expected = {.red = 0x3333, .green = 0x9999, .blue = 0xcccc};
    if (!XAllocColor(display, map, &expected)) return 2;
    XSetWindowBackground(display, fixture, expected.pixel);
    XClearWindow(display, fixture);
    XSync(display, False);
    XImage *image = XGetImage(display, fixture, 8, 8, 1, 1, AllPlanes, ZPixmap);
    if (!image) return 2;
    unsigned long pixel = XGetPixel(image, 0, 0);
    XDestroyImage(image);
    if (pixel != expected.pixel) return 1;
    puts("X11 fixture pixel matched");
    return 0;
}

static int test_selection(Display *display, Window root, Window owner)
{
    char name[96];
    snprintf(name, sizeof(name), "_STAGE0_PRIVATE_SELECTION_%ld", (long)getpid());
    Atom selection = XInternAtom(display, name, False);
    Atom property = XInternAtom(display, "_STAGE0_PROBE_RESULT", False);
    Atom text = XInternAtom(display, "UTF8_STRING", False);
    Window reader = XCreateSimpleWindow(display, root, 0, 0, 1, 1, 0, 0, 0);
    const char fixture[] = "stage0-selection-fixture";
    int result = 1;

    XSetSelectionOwner(display, selection, owner, CurrentTime);
    if (XGetSelectionOwner(display, selection) != owner) goto done;
    XConvertSelection(display, selection, text, property, reader, CurrentTime);
    XFlush(display);
    /* The owner and reader share this single connection and exchange real selection events. */
    for (int attempt = 0; attempt < 100; ++attempt) {
        XEvent event;
        if (XCheckTypedWindowEvent(display, owner, SelectionRequest, &event)) {
            XSelectionRequestEvent request = event.xselectionrequest;
            if (request.requestor != reader || request.property != property ||
                request.selection != selection || request.target != text) continue;
            XChangeProperty(display, reader, property, text, 8, PropModeReplace,
                            (const unsigned char *)fixture, (int)strlen(fixture));
            XEvent reply = {0};
            reply.xselection = (XSelectionEvent){
                .type = SelectionNotify, .display = display, .requestor = reader,
                .selection = selection, .target = text, .property = property, .time = request.time
            };
            XSendEvent(display, reader, False, 0, &reply);
            XFlush(display);
        }
        if (XCheckTypedWindowEvent(display, reader, SelectionNotify, &event)) {
            Atom actual_type;
            int format;
            unsigned long bytes, remaining;
            unsigned char *data = NULL;
            int read = XGetWindowProperty(display, reader, property, 0, 64, True, text,
                                          &actual_type, &format, &bytes, &remaining, &data);
            if (read == Success && actual_type == text && format == 8 && remaining == 0 &&
                bytes == strlen(fixture) && data && memcmp(data, fixture, bytes) == 0) {
                puts("X11 private selection round trip passed");
                result = 0;
            }
            if (data) XFree(data);
            break;
        }
        usleep(10000);
    }

done:
    if (XGetSelectionOwner(display, selection) == owner)
        XSetSelectionOwner(display, selection, None, CurrentTime);
    XDestroyWindow(display, reader);
    return result;
}

int main(int argc, char **argv)
{
    if (argc != 2) {
        fputs("Usage: x11-probe shortcut|window|pixel|clipboard\n", stderr);
        return 1;
    }
    const char *session = getenv("XDG_SESSION_TYPE");
    const char *wayland_display = getenv("WAYLAND_DISPLAY");
    if ((session && strcmp(session, "wayland") == 0) || (wayland_display && *wayland_display)) {
        fputs("unavailable: native Wayland session requires its own probe\n", stderr);
        return 2;
    }
    Display *display = XOpenDisplay(NULL);
    if (!display) {
        fputs("unavailable: no X display\n", stderr);
        return 2;
    }
    XSetErrorHandler(record_error);
    int screen = DefaultScreen(display);
    Window root = RootWindow(display, screen);
    Window fixture = XCreateSimpleWindow(display, root, 30, 30, 160, 120, 0, 0, 0);
    XStoreName(display, fixture, "Stage 0 Disposable X11 Fixture");
    int result = 1;

    if (strcmp(argv[1], "shortcut") == 0) {
        result = test_shortcut(display, root);
    } else if (strcmp(argv[1], "clipboard") == 0) {
        result = test_selection(display, root, fixture);
    } else if (strcmp(argv[1], "window") == 0) {
        XMapWindow(display, fixture);
        result = test_window(display, root, fixture);
    } else if (strcmp(argv[1], "pixel") == 0) {
        /* Unmanaged, in-memory fixture only. Never sample the root window. */
        XSetWindowAttributes attributes = {.override_redirect = True};
        XChangeWindowAttributes(display, fixture, CWOverrideRedirect, &attributes);
        XMapWindow(display, fixture);
        result = test_pixel(display, fixture, DefaultColormap(display, screen));
    }
    XDestroyWindow(display, fixture);
    XCloseDisplay(display);
    if (result) fprintf(stderr, "%s result=%d XError=%d\n", argv[1], result, protocol_error);
    return result;
}
