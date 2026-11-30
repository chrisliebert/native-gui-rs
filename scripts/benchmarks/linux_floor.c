// Minimal GTK4 window used to measure the Linux launch floor with the same
// helper as scripts/benchmarks/run_comparison_linux.py: one GtkWindow titled
// "Floor" and nothing else. Build with
//   cc -O2 -o linux_floor linux_floor.c $(pkg-config --cflags --libs gtk4)
// and time it with
//   linux_time_launch launch --exe ./linux_floor --title Floor
#include <gtk/gtk.h>

static void activate(GtkApplication *app, gpointer data) {
    (void)data;
    GtkWidget *win = gtk_application_window_new(app);
    gtk_window_set_title(GTK_WINDOW(win), "Floor");
    gtk_window_set_default_size(GTK_WINDOW(win), 640, 480);
    gtk_window_present(GTK_WINDOW(win));
}

int main(int argc, char **argv) {
    GtkApplication *app = gtk_application_new(NULL, G_APPLICATION_NON_UNIQUE);
    g_signal_connect(app, "activate", G_CALLBACK(activate), NULL);
    int status = g_application_run(G_APPLICATION(app), argc, argv);
    g_object_unref(app);
    return status;
}
