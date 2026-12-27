cmake_minimum_required(VERSION 3.20)
project(cuebrook-voice CXX)

# VOICE_LIBS is the folder with the ready libraries of sherpa-onnx, and VOICE_HEADERS the one with its two headers.
set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_MSVC_RUNTIME_LIBRARY "MultiThreaded")
find_package(Threads REQUIRED)

add_executable(cuebrook-voice main.cpp)
target_include_directories(cuebrook-voice PRIVATE "${VOICE_HEADERS}")
file(GLOB libraries "${VOICE_LIBS}/*.a" "${VOICE_LIBS}/*.lib")
# The sound card and the C++ wrapper of the examples are not used, and the wrapper is asked for by its name.
list(FILTER libraries EXCLUDE REGEX "portaudio")
if(APPLE)
  target_link_options(cuebrook-voice PRIVATE -Wl,-dead_strip -Wl,-x)
  target_link_libraries(cuebrook-voice PRIVATE ${libraries} "-framework Foundation" "-framework CoreML" Threads::Threads)
elseif(WIN32)
  target_link_libraries(cuebrook-voice PRIVATE ${libraries} Threads::Threads)
else()
  # They were built with the older shape of the texts of C++. With the newer one everything links, and then the names of the models arrive broken.
  target_compile_definitions(cuebrook-voice PRIVATE _GLIBCXX_USE_CXX11_ABI=0)
  # They need each other, so the linker looks at all of them until nothing is missing.
  target_link_options(cuebrook-voice PRIVATE -s -Wl,--gc-sections)
  target_link_libraries(cuebrook-voice PRIVATE -static-libstdc++ -static-libgcc -Wl,--start-group ${libraries} -Wl,--end-group ${CMAKE_DL_LIBS} Threads::Threads)
endif()
