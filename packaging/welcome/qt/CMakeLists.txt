cmake_minimum_required(VERSION 3.22)
project(lottus-welcome VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Svg)
find_package(KF6WindowSystem REQUIRED)

qt_add_executable(lottus-welcome
    src/main.cpp
    src/WelcomeBridge.h
    src/WelcomeBridge.cpp
)

qt_add_resources(lottus-welcome "lottus_welcome_qml"
    PREFIX "/LottusWelcome"
    FILES
        qml/Main.qml
)

target_include_directories(lottus-welcome PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../../common/qt
)

target_link_libraries(lottus-welcome PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    KF6::WindowSystem
)

install(TARGETS lottus-welcome RUNTIME DESTINATION bin)
