#include <X11/Xlib.h>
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

int main(int argc, char** argv) {
    if (argc < 2) return 2;
    Display* d = XOpenDisplay(NULL);
    if (!d) return 3;
    Window root = DefaultRootWindow(d);
    Window w = app_window(d, root);
    if (!w) return 4;
    if (strcmp(argv[1], "id") == 0) {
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
        if (!active) XGetInputFocus(d, &focused, &revert);
        if (active ? (count != 1 || *active != w) : focused != w) {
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
            int x, y;
            Window child;
            XTranslateCoordinates(d, w, root, atoi(argv[2]), atoi(argv[3]), &x, &y, &child);
            XTestFakeMotionEvent(d, DefaultScreen(d), x, y, CurrentTime);
            XTestFakeButtonEvent(d, 1, True, CurrentTime);
            XTestFakeButtonEvent(d, 1, False, CurrentTime);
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
