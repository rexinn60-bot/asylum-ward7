/*
 * GBA linker script: ROM at 0x08000000, working RAM in EWRAM (0x02000000, 256K)
 */
ENTRY(__start)
MEMORY
{
    rom  : ORIGIN = 0x08000000, LENGTH = 32M
    ewram : ORIGIN = 0x02000000, LENGTH = 256K
    iwram : ORIGIN = 0x03000000, LENGTH = 16K
}

SECTIONS
{
    .text 0x08000000 :
    {
        KEEP(*(.header))
        KEEP(*(.crt0))
        *(.text .text.*)
        *(.rodata .rodata.*)
        . = ALIGN(4);
    } > rom

    .data :
    {
        __data_start = .;
        *(.data .data.*)
        . = ALIGN(4);
        __data_end = .;
    } > ewram AT > rom
    __data_lma = LOADADDR(.data);

    /* Optional IWRAM section, left empty by the shipping build */
    .iwram (NOLOAD) :
    {
        __iwram_start = .;
        *(.iwram)
        *(.iwram.*)
        . = ALIGN(4);
        __iwram_end = .;
    } > iwram

    .bss (NOLOAD) :
    {
        __bss_start = .;
        *(.bss .bss.*)
        *(COMMON)
        . = ALIGN(4);
        __bss_end = .;
    } > ewram

    /DISCARD/ :
    {
        *(.ARM.exidx*)
        *(.ARM.attributes)
        *(.comment)
        *(.note*)
    }
}
