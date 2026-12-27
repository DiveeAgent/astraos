// What stands for Windows in our tests: it paints the screen blue and stays.
//     zig cc -target x86_64-uefi -O2 -ffreestanding -fno-stack-protector -mno-red-zone -nostdlib -Wl,-e,EfiMain -o bootmgfw.efi tools/windisk.c
typedef unsigned long long u64; typedef unsigned u32;
#define API __attribute__((ms_abi))
typedef struct { u32 a; unsigned short b, c; unsigned char d[8]; } Guid;
typedef struct { u32 ver, w, h; } Info;
typedef struct { u32 max, mode; Info *info; } Mode;
typedef struct Gop { void *query, *set; u64 (API *blt)(struct Gop *, u32 *, u32, u64, u64, u64, u64, u64, u64, u64); Mode *mode; } Gop;
u64 API EfiMain(void *me, u64 **sys) {
    (void)me; u64 *boot = sys[12]; Gop *g = 0; u32 blue = 0x0078d7; static const Guid GOP = {0x9042a9de, 0x23dc, 0x4a38, {0x96, 0xfb, 0x7a, 0xde, 0xd0, 0x80, 0x51, 0x6a}};
    ((u64 (API *)(u64, u64, u64, void *))boot[32])(0, 0, 0, 0); // (the watchdog)
    ((u64 (API *)(const Guid *, void *, void **))boot[40])(&GOP, 0, (void **)&g); if (g) g->blt(g, &blue, 0, 0, 0, 0, 0, g->mode->info->w, g->mode->info->h, 0);
    for (;;) __asm__ volatile("pause");
}
