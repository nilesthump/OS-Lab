OUTPUT_ARCH(riscv)
ENTRY(_start)
SECTIONS {
  . = 0x80200000;
  .text : ALIGN(4096) { KEEP(*(.text.entry)) *(.text .text.*) }
  . = ALIGN(4096); __ro_start = .;
  .rodata : ALIGN(4096) { *(.rodata .rodata.* .srodata .srodata.*) }
  . = ALIGN(4096); __rw_start = .;
  .data : ALIGN(4096) {
    PROVIDE(__global_pointer$ = . + 0x800);
    *(.data .data.* .sdata .sdata.* .got .got.*)
  }
  .bss (NOLOAD) : ALIGN(4096) {
    __bss_start = .;
    *(.bss .bss.* .sbss .sbss.* COMMON)
    . = ALIGN(4096);
    __bss_end = .;
    __guard = .;
    . += 0x201000;
    __stack_top = .;
  }
  ASSERT(__stack_top <= 0x81000000, "Kernel image overlaps heap")
  /DISCARD/ : { *(.eh_frame*) }
}
