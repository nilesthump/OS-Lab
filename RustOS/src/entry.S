.section .text.entry,"ax"
.globl _start
_start:
    csrwi sie, 0
    csrwi satp, 0
    .option push
    .option norelax
    la gp, __global_pointer$
    .option pop
    la sp, __stack_top
    la t0, __bss_start
    la t1, __bss_end
1:  bgeu t0, t1, 2f
    sd zero, 0(t0)
    addi t0, t0, 8
    j 1b
2:  li t0, 0x6000
    csrs sstatus, t0
    la t0, kernel_fault
    csrw stvec, t0
    tail kmain

.section .text
.balign 4
kernel_fault:
    csrr a0, scause
    csrr a1, sepc
    csrr a2, stval
    tail fatal

# enter(frame, user_satp). Switch address spaces without changing the
# supervisor mappings. The kernel stack and page tables are never user pages.
.globl enter
.balign 4
enter:
    addi sp, sp, -144
    sd ra, 0(sp)
    sd gp, 8(sp)
    sd tp, 16(sp)
    .set slot, 24
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11
    sd s\n, slot(sp)
    .set slot, slot+8
    .endr
    csrr t0, satp
    sd t0, 120(sp)
    frcsr t0
    sd t0, 128(sp)
    sd sp, 264(a0)
    csrw satp, a1
    sfence.vma
    fence.i
    ld t0, 256(a0)
    csrw sepc, t0
    li t0, 0x6020                # SPP=U, SPIE=1, floating point enabled
    csrw sstatus, t0
    la t0, user_trap
    csrw stvec, t0
    csrw sscratch, a0
    mv sp, a0
    ld t0, 528(sp)
    fscsr t0
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    fld f\n, (272+8*\n)(sp)
    .endr
    .irp n,1,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    ld x\n, (8*\n)(sp)
    .endr
    ld sp, 16(sp)
    sret

.balign 4
user_trap:
    csrrw sp, sscratch, sp
    .irp n,1,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    sd x\n, (8*\n)(sp)
    .endr
    csrr t0, sscratch
    sd t0, 16(sp)
    csrr t0, sepc
    sd t0, 256(sp)
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11,12,13,14,15,16,17,18,19,20,21,22,23,24,25,26,27,28,29,30,31
    fsd f\n, (272+8*\n)(sp)
    .endr
    frcsr t0
    sd t0, 528(sp)
    la t0, kernel_fault
    csrw stvec, t0
    ld sp, 264(sp)
    ld t0, 120(sp)
    csrw satp, t0
    sfence.vma
    ld t0, 128(sp)
    fscsr t0
    ld ra, 0(sp)
    ld gp, 8(sp)
    ld tp, 16(sp)
    .set slot, 24
    .irp n,0,1,2,3,4,5,6,7,8,9,10,11
    ld s\n, slot(sp)
    .set slot, slot+8
    .endr
    addi sp, sp, 144
    csrr a0, scause
    csrr a1, stval
    ret

# HSM starts with satp=0, a0=hart ID, a1=private stack top.
.globl secondary_entry
.balign 4
secondary_entry:
    csrwi sie, 0
    .option push
    .option norelax
    la gp, __global_pointer$
    .option pop
    mv sp, a1
    li t0, 0x6000
    csrs sstatus, t0
    la t0, kernel_fault
    csrw stvec, t0
    tail secondary_main
