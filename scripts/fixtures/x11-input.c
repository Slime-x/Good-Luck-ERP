#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/Xatom.h>
#include <X11/keysym.h>
#include <X11/extensions/XTest.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static Window* windows(Display* display, Window root, const char* property, unsigned long* items) {
    Atom actual;
    int format;
    unsigned long remaining;
    unsigned char* value = NULL;
    if (XGetWindowProperty(display, root, XInternAtom(display, property, False),
                           0, 4096, False, XA_WINDOW, &actual, &format,
                           items, &remaining, &value) != Success || actual != XA_WINDOW) {
        if (value) XFree(value);
        return NULL;
    }
    return (Window*)value;
}

static Window app_window(Display* d, Window root) {
    unsigned long count = 0;
    Window* clients = windows(d, root, "_NET_CLIENT_LIST", &count);
    Window match = 0;
    if (!clients) {
        Window root_return, parent_return;
        unsigned int children = 0;
        if (XQueryTree(d, root, &root_return, &parent_return, &clients, &children))
            count = children;
    }
    for (unsigned long i = 0; clients && i < count; ++i) {
        char* title = NULL;
        if (XFetchName(d, clients[i], &title) && title) {
            if (strcmp(title, "Good Luck Footwear ERP") == 0) match = clients[i];
            XFree(title);
        }
    }
    if (clients) XFree(clients);
    return match;
}

static unsigned long window_pid(Display* d, Window w) {
    Atom type;
    int format;
    unsigned long count, remaining, pid = 0;
    unsigned char* value = NULL;
    if (XGetWindowProperty(d, w, XInternAtom(d, "_NET_WM_PID", False), 0, 1, False,
                           XA_CARDINAL, &type, &format, &count, &remaining, &value) == Success
        && type == XA_CARDINAL && format == 32 && count == 1 && value) {
        pid = *(unsigned long*)value;
    }
    if (value) XFree(value);
    return pid;
}

static Window chooser_window(Display* d, Window root, Window app) {
    Window root_return, parent, *children = NULL, match = None;
    unsigned int count = 0;
    unsigned long pid = window_pid(d, app);
    if (!pid || !XQueryTree(d, root, &root_return, &parent, &children, &count)) return None;
    for (unsigned int i = 0; i < count; ++i) {
        XWindowAttributes attributes;
        char* title = NULL;
        if (children[i] != app && XGetWindowAttributes(d, children[i], &attributes)
            && attributes.map_state == IsViewable && XFetchName(d, children[i], &title) && title) {
            if (strcmp(title, "Select File") == 0 && window_pid(d, children[i]) == pid)
                match = children[i];
            XFree(title);
        }
    }
    if (children) XFree(children);
    return match;
}

static int owns_focus(Display* d, Window app, Window focused) {
    for (int depth = 0; depth < 16 && focused > PointerRoot; ++depth) {
        if (focused == app) return 1;
        Window transient;
        if (XGetTransientForHint(d, focused, &transient) && transient != focused) {
            focused = transient;
            continue;
        }
        Window root, parent, *children = NULL;
        unsigned int count;
        if (!XQueryTree(d, focused, &root, &parent, &children, &count)) return 0;
        if (children) XFree(children);
        focused = parent;
    }
    return 0;
}

static int type_path(Display* d, const char* value) {
    for (; *value; ++value) {
        char symbol[2] = {*value, 0};
        const char* key_name = symbol;
        int shifted = 0;
        if (*value >= 'A' && *value <= 'Z') {
            symbol[0] += 'a' - 'A';
            shifted = 1;
        } else if (*value == '/') {
            key_name = "slash";
        } else if (*value == '-') {
            key_name = "minus";
        } else if (*value == '.') {
            key_name = "period";
        }
        KeyCode key = XKeysymToKeycode(d, XStringToKeysym(key_name));
        KeyCode shift = XKeysymToKeycode(d, XK_Shift_L);
        if (!key) return 6;
        if (shifted) XTestFakeKeyEvent(d, shift, True, CurrentTime);
        XTestFakeKeyEvent(d, key, True, CurrentTime);
        XTestFakeKeyEvent(d, key, False, CurrentTime);
        if (shifted) XTestFakeKeyEvent(d, shift, False, CurrentTime);
    }
    return 0;
}

static void click(Display* d, Window window, Window root, int x, int y, unsigned int button) {
    int screen_x, screen_y;
    Window child;
    XTranslateCoordinates(d, window, root, x, y, &screen_x, &screen_y, &child);
    XTestFakeMotionEvent(d, DefaultScreen(d), screen_x, screen_y, CurrentTime);
    XTestFakeButtonEvent(d, button, True, CurrentTime);
    XTestFakeButtonEvent(d, button, False, CurrentTime);
}

int main(int argc, char** argv) {
    if (argc < 2) return 2;
    Display* d = XOpenDisplay(NULL);
    if (!d) return 3;
    Window root = DefaultRootWindow(d);
    Window w = app_window(d, root);
    if (!w) return 4;
    if (strcmp(argv[1], "chooser") == 0 || strcmp(argv[1], "activate-chooser") == 0) {
        Window chooser = chooser_window(d, root, w);
        if (chooser && strcmp(argv[1], "activate-chooser") == 0) {
            XSetInputFocus(d, chooser, RevertToParent, CurrentTime);
            XSync(d, False);
            usleep(160000);
        }
        XCloseDisplay(d);
        return chooser ? 0 : 5;
    } else if (strcmp(argv[1], "chooser-click") == 0 && argc == 4) {
        Window chooser = chooser_window(d, root, w);
        if (!chooser) return 5;
        click(d, chooser, root, atoi(argv[2]), atoi(argv[3]), 1);
    } else if (strcmp(argv[1], "id") == 0) {
        printf("0x%lx\n", w);
    } else if (strcmp(argv[1], "size") == 0) {
        XWindowAttributes a;
        XGetWindowAttributes(d, w, &a);
        printf("%dx%d\n", a.width, a.height);
    } else if (strcmp(argv[1], "activate") == 0) {
        XEvent e = {0};
        e.xclient.type = ClientMessage;
        e.xclient.window = w;
        e.xclient.message_type = XInternAtom(d, "_NET_ACTIVE_WINDOW", False);
        e.xclient.format = 32;
        e.xclient.data.l[0] = 2;
        unsigned long count = 0;
        Window* active = windows(d, root, "_NET_ACTIVE_WINDOW", &count);
        if (active) {
            XFree(active);
            XSendEvent(d, root, False, SubstructureRedirectMask | SubstructureNotifyMask, &e);
        } else {
            XSetInputFocus(d, w, RevertToParent, CurrentTime);
        }
    } else {
        unsigned long count = 0;
        Window* active = windows(d, root, "_NET_ACTIVE_WINDOW", &count);
        Window focused = 0;
        int revert;
        if (active && count == 1) focused = *active;
        else XGetInputFocus(d, &focused, &revert);
        const int typing = strcmp(argv[1], "key") == 0 || strcmp(argv[1], "type") == 0
            || strcmp(argv[1], "keys") == 0;
        const Window chooser = typing ? chooser_window(d, root, w) : None;
        if (focused != w && !(typing && (owns_focus(d, w, focused)
                || (chooser && owns_focus(d, chooser, focused))))) {
            if (active) XFree(active);
            fputs("ERP window is not active\n", stderr);
            return 5;
        }
        if (active) XFree(active);
        if (strcmp(argv[1], "close") == 0) {
            XEvent event = {0};
            event.xclient.type = ClientMessage;
            event.xclient.window = w;
            event.xclient.message_type = XInternAtom(d, "WM_PROTOCOLS", False);
            event.xclient.format = 32;
            event.xclient.data.l[0] = XInternAtom(d, "WM_DELETE_WINDOW", False);
            XSendEvent(d, w, False, NoEventMask, &event);
        } else if (strcmp(argv[1], "resize") == 0 && argc == 4) {
            XResizeWindow(d, w, (unsigned)atoi(argv[2]), (unsigned)atoi(argv[3]));
        } else if (strcmp(argv[1], "click") == 0 && argc == 4) {
            click(d, w, root, atoi(argv[2]), atoi(argv[3]), 1);
        } else if (strcmp(argv[1], "side") == 0 && argc == 5) {
            int button = atoi(argv[2]);
            if (button != 8 && button != 9) return 2;
            click(d, w, root, atoi(argv[3]), atoi(argv[4]), (unsigned int)button);
        } else if (strcmp(argv[1], "type") == 0 && argc == 3) {
            int result = type_path(d, argv[2]);
            if (result) return result;
        } else if (strcmp(argv[1], "pixel") == 0 && argc == 4) {
            XImage* image = XGetImage(d, w, atoi(argv[2]), atoi(argv[3]), 1, 1, AllPlanes, ZPixmap);
            if (!image) return 7;
            printf("%06lx\n", XGetPixel(image, 0, 0) & 0xffffff);
            XDestroyImage(image);
        } else if (strcmp(argv[1], "keys") == 0 && argc >= 3) {
            for (int i = 2; i < argc; ++i) {
                KeyCode key = XKeysymToKeycode(d, XStringToKeysym(argv[i]));
                if (!key) return 6;
                XTestFakeKeyEvent(d, key, True, 35);
                XTestFakeKeyEvent(d, key, False, 20);
            }
        } else if (strcmp(argv[1], "key") == 0 && argc >= 3) {
            for (int i = 2; i < argc; ++i) {
                KeyCode key = XKeysymToKeycode(d, XStringToKeysym(argv[i]));
                if (!key) return 6;
                XTestFakeKeyEvent(d, key, True, CurrentTime);
            }
            for (int i = argc - 1; i >= 2; --i) {
                KeyCode key = XKeysymToKeycode(d, XStringToKeysym(argv[i]));
                XTestFakeKeyEvent(d, key, False, CurrentTime);
            }
        } else {
            return 2;
        }
    }
    XSync(d, False);
    XCloseDisplay(d);
    usleep(160000);
    return 0;
}
