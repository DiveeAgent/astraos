/*
 * paceway: a Wayland program that says how the desktop paces it.
 *   paceway [-f] [-n PICTURES] [-w MS]
 * -f: the whole screen; -w: so long each picture takes to draw. It prints what
 * the desktop says of the screen, and for each picture when it appeared.
 *   zig cc -target x86_64-linux-musl -static -O2 tools/paceway.c -o paceway
 */
#define _GNU_SOURCE
#include <errno.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>
#include <sys/socket.h>
#include <sys/un.h>
#include <time.h>
#include <unistd.h>

static int s; static uint32_t next = 3; static uint32_t out[1024]; static int n;
static double now(void) { struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return t.tv_sec + t.tv_nsec * 1e-9; }
static void begin(uint32_t o, int op) { out[0] = o; out[1] = op; n = 2; }
static void u(uint32_t v) { out[n++] = v; }
static void str(const char *t) { int l = strlen(t) + 1; u(l); memset(out + n, 0, (l + 3) / 4 * 4); memcpy(out + n, t, l); n += (l + 3) / 4; }
static void end(int fd)
{
	out[1] |= (uint32_t)(n * 4) << 16;
	struct iovec v = { out, n * 4 }; char c[CMSG_SPACE(4)] = { 0 };
	struct msghdr m = { .msg_iov = &v, .msg_iovlen = 1 };
	if (fd >= 0) { m.msg_control = c; m.msg_controllen = sizeof(c); struct cmsghdr *h = CMSG_FIRSTHDR(&m); h->cmsg_level = SOL_SOCKET; h->cmsg_type = SCM_RIGHTS; h->cmsg_len = CMSG_LEN(4); memcpy(CMSG_DATA(h), &fd, 4); }
	if (sendmsg(s, &m, 0) < 0) { perror("send"); exit(1); }
}
static uint32_t comp, shm, wm, pres, output, seat, surf, xs, top, pool, buf[3], cb, feed[8];
static int busy[3], W = 800, H = 500, conf, ready, shown, gone; static double at[4096], first_seen; static uint32_t refresh, flags; static int nat;
static void want(uint32_t name, const char *i, uint32_t v, uint32_t *id) { *id = next++; begin(2, 0); u(name); str(i); u(v); u(*id); end(-1); }

static void event(uint32_t o, int op, uint32_t *a, int len)
{
	if (o == 1 && op == 0) { printf("error: object %u code %u %s\n", a[0], a[1], (char *)(a + 3)); exit(1); }
	if (o == 2 && op == 0) {
		char *i = (char *)(a + 2);
		if (!strcmp(i, "wl_compositor")) want(a[0], i, 4, &comp);
		if (!strcmp(i, "wl_shm")) want(a[0], i, 1, &shm);
		if (!strcmp(i, "xdg_wm_base")) want(a[0], i, 1, &wm);
		if (!strcmp(i, "wp_presentation")) want(a[0], i, 1, &pres);
		if (!strcmp(i, "wl_output")) want(a[0], i, 2, &output);
	}
	if (output && o == output && op == 1) printf("output: %d x %d, %.3f Hz\n", (int)a[1], (int)a[2], (int)a[3] / 1000.0);
	if (wm && o == wm && op == 0) { begin(wm, 3); u(a[0]); end(-1); }
	if (top && o == top && op == 0 && (int)a[0] > 0 && !conf) { W = a[0]; H = a[1]; }
	if (xs && o == xs && op == 0) { begin(xs, 4); u(a[0]); end(-1); conf = 1; }
	if (cb && o == cb && op == 0) { ready = 1; cb = 0; }
	for (int i = 0; i < 3; i++) if (buf[i] && o == buf[i] && op == 0) busy[i] = 0;
	for (int i = 0; i < 8; i++) if (feed[i] && o == feed[i]) {
		if (op == 1) { shown++; refresh = a[3]; flags = a[6]; if (nat < 4096) at[nat++] = a[1] + a[2] * 1e-9; feed[i] = 0; }
		if (op == 2) { gone++; feed[i] = 0; }
	}
}
static void turn(void)
{
	static uint32_t b[16384]; static size_t have; ssize_t r = recv(s, (char *)b + have, sizeof(b) - have, 0);
	if (r <= 0) { printf("the desktop hung up\n"); exit(1); } have += r; size_t p = 0;
	while (have - p >= 8) { uint32_t *m = (uint32_t *)((char *)b + p); size_t l = m[1] >> 16; if (have - p < l) break; event(m[0], m[1] & 0xffff, m + 2, l / 4 - 2); p += l; }
	memmove(b, (char *)b + p, have - p); have -= p;
}
static void sync_(void) { uint32_t id = next++; begin(1, 0); u(id); end(-1); cb = id; ready = 0; while (!ready) turn(); }
static int cmp(const void *a, const void *b) { double x = *(double *)a - *(double *)b; return x < 0 ? -1 : x > 0; }

int main(int c, char **v)
{
	int full = 0, most = 300; double work = 0; int o;
	while ((o = getopt(c, v, "fn:w:")) != -1) { if (o == 'f') full = 1; if (o == 'n') most = atoi(optarg); if (o == 'w') work = atof(optarg) / 1000; }
	struct sockaddr_un a = { AF_UNIX }; const char *d = getenv("XDG_RUNTIME_DIR"), *w = getenv("WAYLAND_DISPLAY"); snprintf(a.sun_path, sizeof(a.sun_path), "%s/%s", d ? d : "/tmp", w ? w : "wayland-0");
	s = socket(AF_UNIX, SOCK_STREAM, 0); if (connect(s, (void *)&a, sizeof(a))) { perror(a.sun_path); return 1; }
	begin(1, 1); u(2); end(-1); sync_(); sync_();
	surf = next++; begin(comp, 0); u(surf); end(-1); xs = next++; begin(wm, 2); u(xs); u(surf); end(-1); top = next++; begin(xs, 1); u(top); end(-1);
	begin(top, 2); str("paceway"); end(-1); begin(top, 3); str("paceway"); end(-1); if (full) { begin(top, 11); u(0); end(-1); } begin(surf, 6); end(-1);
	while (!conf) turn();
	size_t z = (size_t)W * H * 4; int fd = memfd_create("p", 0); if (ftruncate(fd, z * 3)) return 1; uint32_t *px = mmap(0, z * 3, 3, MAP_SHARED, fd, 0);
	pool = next++; begin(shm, 0); u(pool); u(z * 3); end(fd); for (int i = 0; i < 3; i++) { buf[i] = next++; begin(pool, 0); u(buf[i]); u(z * i); u(W); u(H); u(W * 4); u(1); end(-1); }
	double from = now(); int made = 0; ready = 1; for (size_t i = 0; i < z * 3 / 4; i++) px[i] = 0xff203040;
	while (made < most && now() - from < 60) {
		int k = 0; while (k < 3 && busy[k]) k++; if (!ready || k == 3) { turn(); continue; }
		double t = now(); int x = made * 7 % (W - 40); for (int y = 100; y < 140 && y < H; y++) for (int i = 0; i < W; i++) px[z / 4 * k + y * W + i] = i >= x && i < x + 40 ? 0xffff4080 : 0xff203040; while (now() - t < work) ;
		begin(surf, 1); u(buf[k]); u(0); u(0); end(-1); begin(surf, 2); u(0); u(100); u(W); u(40); end(-1); cb = next++; begin(surf, 3); u(cb); end(-1); ready = 0;
		int q = 0; while (q < 8 && feed[q]) q++; if (q < 8 && pres) { feed[q] = next++; begin(pres, 1); u(surf); u(feed[q]); end(-1); }
		begin(surf, 6); end(-1); busy[k] = 1; made++;
	}
	double took = now() - from; for (int i = 0; i < 20 && shown + gone < made; i++) { usleep(1000); sync_(); }
	static double g[4096]; int ng = 0; for (int i = 1; i < nat; i++) g[ng++] = (at[i] - at[i - 1]) * 1000; qsort(g, ng, sizeof(*g), cmp);
	printf("%d x %d: %d pictures in %.2f s (%.1f each second), %d appeared, %d were passed over\n", W, H, made, took, made / took, shown, gone);
	if (ng > 4) printf("refresh %.3f ms, flags %u; between two: median %.2f, 95%% %.2f, worst %.2f ms\n", refresh / 1e6, flags, g[ng / 2], g[ng * 95 / 100], g[ng - 1]);
	return 0;
}
