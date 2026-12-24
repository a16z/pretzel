// Wrappers of the transport routines: each calls `X_impl` and then stores zero over a fixed range
// of stack below its own frame. The Rust contract is in `ct_interval_transport.rs`.
#define SYM(x) _##x
.text
.p2align 2
.global SYM(pretzel44_interval_prepare_slots)
SYM(pretzel44_interval_prepare_slots):
.cfi_startproc
stp x29, x30, [sp, #-16]!
.cfi_def_cfa_offset 16
.cfi_offset x29, -16
.cfi_offset x30, -8
mov x29, sp
bl SYM(pretzel44_interval_prepare_slots_impl)
sub sp, sp, #2048
.cfi_def_cfa_offset 2064
mov x16, sp
mov x17, #128
1:
stp xzr, xzr, [x16], #16
subs x17, x17, #1
b.ne 1b
add sp, sp, #2048
.cfi_def_cfa_offset 16
mov x1, #0
mov x2, #0
mov x3, #0
mov x4, #0
mov x5, #0
mov x6, #0
mov x7, #0
mov x8, #0
mov x9, #0
mov x10, #0
mov x11, #0
mov x12, #0
mov x13, #0
mov x14, #0
mov x15, #0
mov x16, #0
mov x17, #0
movi v0.16b, #0
movi v1.16b, #0
movi v2.16b, #0
movi v3.16b, #0
movi v4.16b, #0
movi v5.16b, #0
movi v6.16b, #0
movi v7.16b, #0
movi v16.16b, #0
movi v17.16b, #0
movi v18.16b, #0
movi v19.16b, #0
movi v20.16b, #0
movi v21.16b, #0
movi v22.16b, #0
movi v23.16b, #0
movi v24.16b, #0
movi v25.16b, #0
movi v26.16b, #0
movi v27.16b, #0
movi v28.16b, #0
movi v29.16b, #0
movi v30.16b, #0
movi v31.16b, #0
mov v8.d[1], xzr
mov v9.d[1], xzr
mov v10.d[1], xzr
mov v11.d[1], xzr
mov v12.d[1], xzr
mov v13.d[1], xzr
mov v14.d[1], xzr
mov v15.d[1], xzr
msr nzcv, xzr
ldp x29, x30, [sp]
.cfi_restore x30
.cfi_restore x29
stp xzr, xzr, [sp]
add sp, sp, #16
.cfi_def_cfa_offset 0
ret
.cfi_endproc
.p2align 2
.global SYM(pretzel44_interval_coarse_step)
SYM(pretzel44_interval_coarse_step):
.cfi_startproc
sub sp, sp, #32
.cfi_def_cfa_offset 32
stp x29, x30, [sp, #16]
.cfi_offset x29, -16
.cfi_offset x30, -8
add x29, sp, #16
ldr x9, [sp, #32]
str x9, [sp]
str xzr, [sp, #8]
bl SYM(pretzel44_interval_coarse_step_impl)
sub sp, sp, #64
.cfi_def_cfa_offset 96
mov x16, sp
mov x17, #4
1:
stp xzr, xzr, [x16], #16
subs x17, x17, #1
b.ne 1b
add sp, sp, #64
.cfi_def_cfa_offset 32
mov x1, #0
mov x2, #0
mov x3, #0
mov x4, #0
mov x5, #0
mov x6, #0
mov x7, #0
mov x8, #0
mov x9, #0
mov x10, #0
mov x11, #0
mov x12, #0
mov x13, #0
mov x14, #0
mov x15, #0
mov x16, #0
mov x17, #0
mov x0, #0
movi v0.16b, #0
movi v1.16b, #0
movi v2.16b, #0
movi v3.16b, #0
movi v4.16b, #0
movi v5.16b, #0
movi v6.16b, #0
movi v7.16b, #0
movi v16.16b, #0
movi v17.16b, #0
movi v18.16b, #0
movi v19.16b, #0
movi v20.16b, #0
movi v21.16b, #0
movi v22.16b, #0
movi v23.16b, #0
movi v24.16b, #0
movi v25.16b, #0
movi v26.16b, #0
movi v27.16b, #0
movi v28.16b, #0
movi v29.16b, #0
movi v30.16b, #0
movi v31.16b, #0
mov v8.d[1], xzr
mov v9.d[1], xzr
mov v10.d[1], xzr
mov v11.d[1], xzr
mov v12.d[1], xzr
mov v13.d[1], xzr
mov v14.d[1], xzr
mov v15.d[1], xzr
msr nzcv, xzr
ldp x29, x30, [sp, #16]
.cfi_restore x30
.cfi_restore x29
stp xzr, xzr, [sp, #16]
stp xzr, xzr, [sp]
add sp, sp, #32
.cfi_def_cfa_offset 0
ret
.cfi_endproc
.p2align 2
.global SYM(pretzel44_interval_finish_deferred)
SYM(pretzel44_interval_finish_deferred):
.cfi_startproc
stp x29, x30, [sp, #-16]!
.cfi_def_cfa_offset 16
.cfi_offset x29, -16
.cfi_offset x30, -8
mov x29, sp
bl SYM(pretzel44_interval_finish_deferred_impl)
sub sp, sp, #256
.cfi_def_cfa_offset 272
mov x16, sp
mov x17, #16
1:
stp xzr, xzr, [x16], #16
subs x17, x17, #1
b.ne 1b
add sp, sp, #256
.cfi_def_cfa_offset 16
mov x1, #0
mov x2, #0
mov x3, #0
mov x4, #0
mov x5, #0
mov x6, #0
mov x7, #0
mov x8, #0
mov x9, #0
mov x10, #0
mov x11, #0
mov x12, #0
mov x13, #0
mov x14, #0
mov x15, #0
mov x16, #0
mov x17, #0
movi v0.16b, #0
movi v1.16b, #0
movi v2.16b, #0
movi v3.16b, #0
movi v4.16b, #0
movi v5.16b, #0
movi v6.16b, #0
movi v7.16b, #0
movi v16.16b, #0
movi v17.16b, #0
movi v18.16b, #0
movi v19.16b, #0
movi v20.16b, #0
movi v21.16b, #0
movi v22.16b, #0
movi v23.16b, #0
movi v24.16b, #0
movi v25.16b, #0
movi v26.16b, #0
movi v27.16b, #0
movi v28.16b, #0
movi v29.16b, #0
movi v30.16b, #0
movi v31.16b, #0
mov v8.d[1], xzr
mov v9.d[1], xzr
mov v10.d[1], xzr
mov v11.d[1], xzr
mov v12.d[1], xzr
mov v13.d[1], xzr
mov v14.d[1], xzr
mov v15.d[1], xzr
msr nzcv, xzr
ldp x29, x30, [sp]
.cfi_restore x30
.cfi_restore x29
stp xzr, xzr, [sp]
add sp, sp, #16
.cfi_def_cfa_offset 0
ret
.cfi_endproc
.p2align 2
.global SYM(pretzel44_interval_prepare_key)
SYM(pretzel44_interval_prepare_key):
.cfi_startproc
stp x29, x30, [sp, #-16]!
.cfi_def_cfa_offset 16
.cfi_offset x29, -16
.cfi_offset x30, -8
mov x29, sp
bl SYM(pretzel44_interval_prepare_key_impl)
sub sp, sp, #4096
.cfi_def_cfa_offset 4112
mov x16, sp
mov x17, #256
1:
stp xzr, xzr, [x16], #16
subs x17, x17, #1
b.ne 1b
add sp, sp, #4096
.cfi_def_cfa_offset 16
mov x0, #0
mov x1, #0
mov x2, #0
mov x3, #0
mov x4, #0
mov x5, #0
mov x6, #0
mov x7, #0
mov x8, #0
mov x9, #0
mov x10, #0
mov x11, #0
mov x12, #0
mov x13, #0
mov x14, #0
mov x15, #0
mov x16, #0
mov x17, #0
movi v0.16b, #0
movi v1.16b, #0
movi v2.16b, #0
movi v3.16b, #0
movi v4.16b, #0
movi v5.16b, #0
movi v6.16b, #0
movi v7.16b, #0
movi v16.16b, #0
movi v17.16b, #0
movi v18.16b, #0
movi v19.16b, #0
movi v20.16b, #0
movi v21.16b, #0
movi v22.16b, #0
movi v23.16b, #0
movi v24.16b, #0
movi v25.16b, #0
movi v26.16b, #0
movi v27.16b, #0
movi v28.16b, #0
movi v29.16b, #0
movi v30.16b, #0
movi v31.16b, #0
mov v8.d[1], xzr
mov v9.d[1], xzr
mov v10.d[1], xzr
mov v11.d[1], xzr
mov v12.d[1], xzr
mov v13.d[1], xzr
mov v14.d[1], xzr
mov v15.d[1], xzr
msr nzcv, xzr
ldp x29, x30, [sp]
.cfi_restore x30
.cfi_restore x29
stp xzr, xzr, [sp]
add sp, sp, #16
.cfi_def_cfa_offset 0
ret
.cfi_endproc

#ifdef PRETZEL_NATIVE_TRANSPORT_BATCH
.text
.p2align 2
.global SYM(pretzel44_interval_batch)
SYM(pretzel44_interval_batch):
.cfi_startproc
stp x29, x30, [sp, #-16]!
.cfi_def_cfa_offset 16
.cfi_offset x29, -16
.cfi_offset x30, -8
mov x29, sp
bl SYM(pretzel44_interval_batch_impl)
sub sp, sp, #512
.cfi_def_cfa_offset 528
mov x16, sp
mov x17, #32
1:
stp xzr, xzr, [x16], #16
subs x17, x17, #1
b.ne 1b
add sp, sp, #512
.cfi_def_cfa_offset 16
mov x1, #0
mov x2, #0
mov x3, #0
mov x4, #0
mov x5, #0
mov x6, #0
mov x7, #0
mov x8, #0
mov x9, #0
mov x10, #0
mov x11, #0
mov x12, #0
mov x13, #0
mov x14, #0
mov x15, #0
mov x16, #0
mov x17, #0
movi v0.16b, #0
movi v1.16b, #0
movi v2.16b, #0
movi v3.16b, #0
movi v4.16b, #0
movi v5.16b, #0
movi v6.16b, #0
movi v7.16b, #0
movi v16.16b, #0
movi v17.16b, #0
movi v18.16b, #0
movi v19.16b, #0
movi v20.16b, #0
movi v21.16b, #0
movi v22.16b, #0
movi v23.16b, #0
movi v24.16b, #0
movi v25.16b, #0
movi v26.16b, #0
movi v27.16b, #0
movi v28.16b, #0
movi v29.16b, #0
movi v30.16b, #0
movi v31.16b, #0
mov v8.d[1], xzr
mov v9.d[1], xzr
mov v10.d[1], xzr
mov v11.d[1], xzr
mov v12.d[1], xzr
mov v13.d[1], xzr
mov v14.d[1], xzr
mov v15.d[1], xzr
msr nzcv, xzr
ldp x29, x30, [sp]
.cfi_restore x30
.cfi_restore x29
stp xzr, xzr, [sp]
add sp, sp, #16
.cfi_def_cfa_offset 0
ret
.cfi_endproc

#endif
