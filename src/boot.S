# BIOS boot sector. Load kernel below 128 KiB from floppy or fixed disk.
.code16
.global _start
_start:
    ljmp $0, $real
real:
    cli
    xor %ax,%ax
    mov %ax,%ss
    mov $0x7c00,%sp
    mov %ax,%ds
    mov %dl,drive
    sti
    mov $1,%bp
load:
    mov drive,%dl
    test $0x80,%dl
    jz floppy
    mov %bp,lba
    mov $dap,%si
    mov $0x42,%ah
    int $0x13
    jmp check
floppy:
    mov segment,%ax
    mov %ax,%es
    xor %bx,%bx
    mov %bp,%ax
    mov $18,%cl
    div %cl
    mov %ah,%cl
    inc %cl
    mov %al,%dh
    and $1,%dh
    shr %al
    mov %al,%ch
    mov $0x0201,%ax
    int $0x13
check:
    jc fail
    addw $32,segment
    inc %bp
    cmp $(SECTORS+1),%bp
    jb load
    cli
    cld
    xor %ax,%ax
    mov %ax,%es
    mov $0x1000,%di
    mov $6144,%cx
    rep stosw
    movl $0x2003,0x1000
    movl $0x3003,0x2000
    movl $0x83,0x3000
    mov $0x1000,%eax
    mov %eax,%cr3
    mov $0x620,%eax
    mov %eax,%cr4
    mov $0xc0000080,%ecx
    rdmsr
    or $0x100,%eax
    wrmsr
    lgdt descriptor
    mov %cr0,%eax
    and $0xfffffff3,%eax
    or $0x80000003,%eax
    mov %eax,%cr0
    ljmp $8,$long
fail:
    mov $0x0e45,%ax
    int $0x10
    cli
1:  hlt
    jmp 1b
.code64
long:
    mov $16,%ax
    mov %ax,%ds
    mov %ax,%es
    mov %ax,%ss
    mov $0x80000,%esp
    mov $0x10000,%eax
    call *%rax
    ud2
.balign 8
gdt:
    .quad 0,0x00af9a000000ffff,0x00cf92000000ffff
descriptor:
    .word 23
    .long gdt
drive: .byte 0
.balign 4
dap: .byte 16,0
    .word 1,0
segment: .word 0x1000
lba: .quad 1
.org 510
.word 0xaa55
