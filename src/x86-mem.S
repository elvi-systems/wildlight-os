.text
.global memcpy
memcpy:
 mov rax,rdi
 mov rcx,rdx
 rep movsb
 ret
.global memset
memset:
 mov r8,rdi
 mov rcx,rdx
 mov eax,esi
 rep stosb
 mov rax,r8
 ret
.global bcmp
bcmp:
 xor eax,eax
 mov rcx,rdx
 repe cmpsb
 setne al
 ret
.global memmove
memmove:
 cmp rdi,rsi
 jbe memcpy
 mov rax,rdi
 mov rcx,rdx
 lea rdi,[rdi+rdx-1]
 lea rsi,[rsi+rdx-1]
 std
 rep movsb
 cld
 ret
