cmake_minimum_required(VERSION 3.22)
project(lottus-update-center VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Svg)
find_package(KF6WindowSystem REQUIRED)

qt_add_executable(lottus-update-center
    src/main.cpp
    src/UpdateBridge.h
    src/UpdateBridge.cpp
)

qt_add_resources(lottus-update-center "lottus_update_center_qml"
    PREFIX "/LottusUpdateCenter"
    FILES
        qml/Main.qml
)

target_include_directories(lottus-update-center PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../../common/qt
)

target_link_libraries(lottus-update-center PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    KF6::WindowSystem
)

install(TARGETS lottus-update-center RUNTIME DESTINATION bin)
