ENTRY(agent_main)
PHDRS { agent PT_LOAD FLAGS(5); }
SECTIONS {
 . = USER_BASE;
 .text : { KEEP(*(.entry)) *(.text .text.*) } :agent
 .rodata : { *(.rodata .rodata.*) *(.got*) } :agent
 .data : { *(.data .data.* .bss .bss.*) } :agent
 /DISCARD/ : { *(.comment*) *(.note*) *(.eh_frame*) }
 ASSERT(SIZEOF(.data)==0,"mutable globals forbidden")
 ASSERT(. <= USER_BASE + 8192,"agent exceeds code budget")
}
