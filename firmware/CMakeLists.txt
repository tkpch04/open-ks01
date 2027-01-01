cmake_minimum_required(VERSION 3.20)
project(open_ks01_firmware C)

set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)

set(CORE_SRCS
    src/bsp_ks01.c
    src/safety_boot.c
    src/thermal_guard.c
    src/flash_config.c
    src/lpi2c3_rt1052.c
    src/es9038q2m.c
    src/oled_ssd1306.c
    src/flexio2_audio.c
    src/audio_clock_dma.c
    src/flexspi_nor.c
    src/sdp_recovery.c
    src/peq_dsp.c
    src/hid_protocol.c
    src/usb_descriptors.c
    src/usb_ks01.c
)

if(CMAKE_CROSSCOMPILING)
    option(OPENKS01_HW_FAULT_TEST "Build test-only firmware with lowered thermal limits and WDOG hang trigger" OFF)
    option(OPENKS01_ALLOW_TEST_ONLY_BUILD "Explicit opt-in required alongside OPENKS01_HW_FAULT_TEST" OFF)
    if(OPENKS01_HW_FAULT_TEST AND NOT OPENKS01_ALLOW_TEST_ONLY_BUILD)
        message(FATAL_ERROR "OPENKS01_HW_FAULT_TEST requires -DOPENKS01_ALLOW_TEST_ONLY_BUILD=ON and must never be used for releases")
    endif()

    set(FW_TARGET_NAME open_ks01)
    if(OPENKS01_HW_FAULT_TEST)
        set(FW_TARGET_NAME open_ks01_fault_test)
    endif()

    set(TUSB_DIR ${CMAKE_CURRENT_SOURCE_DIR}/third_party/tinyusb/src)
    set(TUSB_SRCS
        ${TUSB_DIR}/tusb.c
        ${TUSB_DIR}/common/tusb_fifo.c
        ${TUSB_DIR}/device/usbd.c
        ${TUSB_DIR}/device/usbd_control.c
        ${TUSB_DIR}/portable/chipidea/ci_hs/dcd_ci_hs.c
        ${TUSB_DIR}/class/hid/hid_device.c
        ${TUSB_DIR}/class/audio/audio_device.c
    )

    add_library(tinyusb_rt1052 STATIC ${TUSB_SRCS})
    target_include_directories(tinyusb_rt1052 PUBLIC ${TUSB_DIR} src)
    target_compile_options(tinyusb_rt1052 PRIVATE -Wno-unused-parameter)

    add_executable(${FW_TARGET_NAME}.elf
        src/startup_mimxrt1052.c
        ${CORE_SRCS}
        src/main.c
    )
    target_include_directories(${FW_TARGET_NAME}.elf PRIVATE src ${TUSB_DIR})
    target_compile_options(${FW_TARGET_NAME}.elf PRIVATE -Wall -Wextra -Werror)
    set_source_files_properties(
        src/flash_config.c src/hid_protocol.c src/main.c src/oled_ssd1306.c
        PROPERTIES COMPILE_OPTIONS "-Os"
    )
    if(OPENKS01_HW_FAULT_TEST)
        target_compile_definitions(${FW_TARGET_NAME}.elf PRIVATE OPENKS01_HW_FAULT_TEST=1)
    endif()
    target_link_options(${FW_TARGET_NAME}.elf PRIVATE
        -T${CMAKE_CURRENT_SOURCE_DIR}/linker/mimxrt1052_itcm.ld
        -Wl,-Map=${CMAKE_CURRENT_BINARY_DIR}/${FW_TARGET_NAME}.map
    )
    target_link_libraries(${FW_TARGET_NAME}.elf PRIVATE tinyusb_rt1052 m)
    add_custom_command(TARGET ${FW_TARGET_NAME}.elf POST_BUILD
        COMMAND ${CMAKE_OBJCOPY} -O binary $<TARGET_FILE:${FW_TARGET_NAME}.elf> ${CMAKE_CURRENT_BINARY_DIR}/${FW_TARGET_NAME}.bin
        COMMAND ${CMAKE_SIZE} $<TARGET_FILE:${FW_TARGET_NAME}.elf>
    )
else()
    add_executable(test_ks01 ${CORE_SRCS} tests/test_ks01.c)
    target_include_directories(test_ks01 PRIVATE src)
    target_compile_definitions(test_ks01 PRIVATE OPENKS01_HOST_TEST=1)
    target_compile_options(test_ks01 PRIVATE -Wall -Wextra -Werror)
    if(NOT MSVC)
        target_link_libraries(test_ks01 PRIVATE m)
    endif()
    enable_testing()
    add_test(NAME ks01_unit_tests COMMAND test_ks01)
endif()
