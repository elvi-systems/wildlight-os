.text
.weak memset
memset:
 mov x3,x0
 cbz x2,2f
1: strb w1,[x3],#1
 subs x2,x2,#1
 b.ne 1b
2: ret
.weak memmove
memmove:
 cmp x0,x1
 b.ls memcpy
 cbz x2,2f
1: sub x2,x2,#1
 ldrb w3,[x1,x2]
 strb w3,[x0,x2]
 cbnz x2,1b
2: ret
.weak memcpy
memcpy:
 mov x3,x0
 cbz x2,2f
1: ldrb w4,[x1],#1
 strb w4,[x3],#1
 subs x2,x2,#1
 b.ne 1b
2: ret
.weak memcmp
.weak bcmp
bcmp:
memcmp:
 cbz x2,2f
1: ldrb w3,[x0],#1
 ldrb w4,[x1],#1
 subs w5,w3,w4
 b.ne 3f
 subs x2,x2,#1
 b.ne 1b
2: mov w5,wzr
3: mov w0,w5
 ret
