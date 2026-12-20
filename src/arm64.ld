ENTRY(_start)
PHDRS { code PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); }
SECTIONS {
 . = 0x40080000;
 .text : { KEEP(*(.boot)) *(.text .text.*) } :code
 .rodata : { KEEP(*(.notices)) *(.rodata .rodata.*) } :code
 .data : { *(.got*) *(.data .data.*) } :data
 .bss : { *(.bss .bss.*) } :data
 /DISCARD/ : { *(.eh_frame*) *(.comment*) *(.note*) }
 ASSERT(SIZEOF(.bss)==0,"unexpected bss")
 ASSERT(. <= 0x40100000,"kernel overlaps translation table")
 ASSERT(_start==0x40080000,"wrong entry")
}
