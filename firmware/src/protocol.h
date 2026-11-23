#ifndef PM5_PROTOCOL_H
#define PM5_PROTOCOL_H

#include <stddef.h>
#include <stdint.h>

typedef int (*pm5_write_fn)(const uint8_t *data, uint16_t len);
typedef void (*pm5_reboot_fn)(void);

void protocol_init(pm5_write_fn write_fn, pm5_reboot_fn reboot_fn);

/* Feed bytes from USB CDC in any chunking. Complete frames are answered by
 * calling the write function passed to protocol_init(). */
void protocol_feed(const uint8_t *data, size_t len);

#endif
