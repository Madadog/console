/* Build: see carts/build.sh, or the clang line at the top of sdk/lumen.h */
#include "lumen.h"
static const char msg[] = "HELLO FROM C";
void init(void) { set_mode(160, 90, LUMEN_INDEXED); }
void update(void) {}
void draw(void) {
    cls(1);
    for (int i = 0; i < 8; i++) circfill(20 + i * 17, 50, 6 + (i & 1) * 2, 4 + i);
    text(msg, sizeof msg - 1, 4, 4, 7);
}
