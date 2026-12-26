// SPDX-License-Identifier: GPL-3.0-or-later
// Android 13 ARM64. ResourceManager and OMX already belong to trames-media.
// Only publish the platform's MediaPlayerService here.
#include <dlfcn.h>
#include <signal.h>
#include <stdio.h>
#include <unistd.h>

int main(void) {
    if (getuid() != 1013) {
        fputs("trames-player requires Android's media user\n", stderr);
        return 1;
    }
    signal(SIGPIPE, SIG_IGN);
    void *player = dlopen("libmediaplayerservice.so", RTLD_NOW);
    if (!player) {
        fprintf(stderr, "Cannot load media service: %s\n", dlerror());
        return 1;
    }
    void (*configure)(size_t, _Bool) =
        dlsym(player, "_ZN7android8hardware22configureRpcThreadpoolEmb");
    void (*publish)(void) =
        dlsym(player, "_ZN7android18MediaPlayerService11instantiateEv");
    void (*start)(void) = dlsym(player, "ABinderProcess_startThreadPool");
    void (*join)(void) = dlsym(player, "ABinderProcess_joinThreadPool");
    if (!configure || !publish || !start || !join) {
        fputs("Unsupported Android media service ABI\n", stderr);
        return 1;
    }
    // Codec2 needs a hardware Binder pool before the first player request.
    configure(16, 0);
    publish();
    start();
    join();
    return 1;
}
