/* Entire worker runs in SRAM. BUFFER/CONTROL match flash_protocol.rs.
 * No code, BSS, heap or stack may be allocated in these transfer regions. */
MEMORY {
    FLASH   : ORIGIN = 0x20000000, LENGTH = 16K
    RAM     : ORIGIN = 0x20004000, LENGTH = 40K
    STACK   : ORIGIN = 0x2000e000, LENGTH = 8K
    BUFFER  : ORIGIN = 0x20050000, LENGTH = 64K
    CONTROL : ORIGIN = 0x20060000, LENGTH = 4K
}
_stack_start = ORIGIN(STACK) + LENGTH(STACK);
