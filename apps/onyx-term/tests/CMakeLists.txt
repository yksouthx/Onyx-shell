add_executable(onyx_term_tests
    main.c
    test_strutil.c
    test_config_paths.c
    test_strbuf.c
    test_calmconf.c
    test_theme.c
    test_profile.c
    test_repair.c
    test_app_sync.c
    test_color_scheme.c
    test_emulator.c
    test_alias_table.c
    test_dir_stack.c
    test_history.c
    test_edit_buffer.c
    test_execute.c
)
target_link_libraries(onyx_term_tests PRIVATE onyx_term_core)
target_include_directories(onyx_term_tests PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})

add_test(NAME onyx_term_tests COMMAND onyx_term_tests)
