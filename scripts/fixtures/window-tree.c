#include <atspi/atspi.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static void print_geometry(AtspiAccessible *node) {
    AtspiComponent *component = atspi_accessible_get_component_iface(node);
    if (!component) return;
    AtspiRect *rect = atspi_component_get_extents(component, ATSPI_COORD_TYPE_WINDOW, NULL);
    if (rect && rect->width > 0 && rect->height > 0) {
        printf("%d %d\n", rect->x + rect->width / 2, rect->y + rect->height / 2);
    }
    g_free(rect);
    g_object_unref(component);
}

static int reads_text(AtspiRole role) {
    return role == ATSPI_ROLE_PARAGRAPH || role == ATSPI_ROLE_ALERT
        || role == ATSPI_ROLE_STATIC || role == ATSPI_ROLE_TEXT
        || role == ATSPI_ROLE_TABLE_CELL || role == ATSPI_ROLE_DESCRIPTION_VALUE
        || role == ATSPI_ROLE_STATUS_BAR;
}

static void print_tree(AtspiAccessible *node, int depth, const char *label, const char *filter_role) {
    if (depth > 35) return;
    char *role = atspi_accessible_get_role_name(node, NULL);
    char *name = atspi_accessible_get_name(node, NULL);
    if (label) {
        if (name && strcmp(name, label) == 0 && (!filter_role || (role && strcmp(role, filter_role) == 0)))
            print_geometry(node);
    } else if (role && name && *name) {
        AtspiStateSet *states = atspi_accessible_get_state_set(node);
        const char *selected = states && atspi_state_set_contains(states, ATSPI_STATE_SELECTED)
            ? " [selected]" : "";
        const char *focused = states && atspi_state_set_contains(states, ATSPI_STATE_FOCUSED)
            ? " [focused]" : "";
        printf("%s%s%s %s\n", role, selected, focused, name);
        if (states) g_object_unref(states);
    } else if (reads_text(atspi_accessible_get_role(node, NULL))) {
        AtspiText *text = atspi_accessible_get_text_iface(node);
        if (text) {
            char *value = atspi_text_get_text(text, 0, -1, NULL);
            if (value && *value) printf("%s %s\n", role ? role : "text", value);
            g_free(value);
            g_object_unref(text);
        }
    }
    g_free(role);
    g_free(name);
    int count = atspi_accessible_get_child_count(node, NULL);
    for (int index = 0; index < count; ++index) {
        AtspiAccessible *child = atspi_accessible_get_child_at_index(node, index, NULL);
        if (!child) continue;
        print_tree(child, depth + 1, label, filter_role);
        g_object_unref(child);
    }
}

int main(int argc, char **argv) {
    if (argc < 2 || argc > 4 || atspi_init() != 0) return 2;
    guint pid = (guint)strtoul(argv[1], NULL, 10);
    AtspiAccessible *desktop = atspi_get_desktop(0);
    if (!desktop) return 1;
    int count = atspi_accessible_get_child_count(desktop, NULL);
    for (int index = 0; index < count; ++index) {
        AtspiAccessible *child = atspi_accessible_get_child_at_index(desktop, index, NULL);
        if (!child) continue;
        if (atspi_accessible_get_process_id(child, NULL) == pid) {
            print_tree(child, 0, argc >= 3 ? argv[2] : NULL, argc == 4 ? argv[3] : NULL);
        }
        g_object_unref(child);
    }
    g_object_unref(desktop);
    atspi_exit();
    return 0;
}
