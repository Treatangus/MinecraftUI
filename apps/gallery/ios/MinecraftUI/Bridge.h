#ifndef MINECRAFTUI_GALLERY_BRIDGE_H
#define MINECRAFTUI_GALLERY_BRIDGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

typedef struct MinecraftUIHost MinecraftUIHost;
typedef void (*MinecraftUIWakeFrame)(void * _Nullable context);
MinecraftUIHost * _Nullable minecraftui_ios_create(void);
void minecraftui_ios_destroy(MinecraftUIHost * _Nonnull host);
void minecraftui_ios_set_frame_waker(MinecraftUIHost * _Nonnull host,
                                    MinecraftUIWakeFrame _Nullable callback,
                                    void * _Nullable context);
void minecraftui_ios_set_locale(MinecraftUIHost * _Nonnull host,
                                const uint8_t * _Nonnull tag, size_t length);
void minecraftui_ios_set_font_scale(MinecraftUIHost * _Nonnull host, float scale);
bool minecraftui_ios_draw(MinecraftUIHost * _Nonnull host, uint8_t * _Nonnull pixels,
                          size_t width, size_t height, size_t row_bytes, size_t capacity,
                          float scale);
bool minecraftui_ios_render(MinecraftUIHost * _Nonnull host, uint8_t * _Nonnull pixels,
                            size_t width, size_t height, size_t row_bytes, size_t capacity,
                            float scale, uint64_t now, bool * _Nonnull animated);
bool minecraftui_ios_pointer(MinecraftUIHost * _Nonnull host, uint8_t kind, float x, float y,
                             uint64_t now, bool touch);
bool minecraftui_ios_key(MinecraftUIHost * _Nonnull host, uint8_t kind, uint64_t now);
bool minecraftui_ios_accepts_text(MinecraftUIHost * _Nonnull host);
bool minecraftui_ios_input_text(MinecraftUIHost * _Nonnull host, const uint8_t * _Nonnull text,
                                size_t length, uint64_t now);
bool minecraftui_ios_tick(MinecraftUIHost * _Nonnull host, uint64_t now);
int64_t minecraftui_ios_frame_delay(MinecraftUIHost * _Nonnull host);
uint16_t minecraftui_ios_take_sound(MinecraftUIHost * _Nonnull host);
void minecraftui_ios_trim(MinecraftUIHost * _Nonnull host);
const uint8_t * _Nullable minecraftui_ios_sound_wave(uint8_t kind, size_t * _Nonnull length);

#endif
