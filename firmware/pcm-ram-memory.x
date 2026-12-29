/* The SWD payload stays in the striped 512 KiB. Both stacks grow down. */
MEMORY {
    FLASH : ORIGIN = 0x20000000, LENGTH = 16K
    RAM   : ORIGIN = 0x20004000, LENGTH = 496K
    SRAM8 : ORIGIN = 0x20080000, LENGTH = 4K
    SRAM9 : ORIGIN = 0x20081000, LENGTH = 4K
}

_stack_end = ORIGIN(SRAM8);
_stack_start = _stack_end + LENGTH(SRAM8);

SECTIONS {
    .core1_stack (NOLOAD) : ALIGN(8) {
        _core1_stack_end = .;
        KEEP(*(.core1_stack));
        _core1_stack_start = .;
    } > SRAM9
} INSERT BEFORE .got;

ASSERT(SIZEOF(.core1_stack) == LENGTH(SRAM9), "PCM core 1 stack must fill SRAM9");
