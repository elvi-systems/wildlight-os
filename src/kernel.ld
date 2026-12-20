ENTRY(start)
PHDRS { code PT_LOAD FLAGS(5); data PT_LOAD FLAGS(6); }
SECTIONS {
 . = 0x10000;
 .text : { KEEP(*(.text.start)) *(.text .text.*) } :code
 .rodata : { KEEP(*(.notices)) *(.rodata .rodata.*) }
 .data : { *(.got*) *(.data .data.*) } :data
 .bss : { *(.bss .bss.*) }
 /DISCARD/ : { *(.eh_frame*) *(.comment*) *(.note*) }
 ASSERT(SIZEOF(.bss)==0, "boot path expects no BSS")
 ASSERT(. <= 0x20000, "kernel overlaps page arena")
 ASSERT(start==0x10000, "entry must come first")
}
