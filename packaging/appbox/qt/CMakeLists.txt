cmake_minimum_required(VERSION 3.22)
project(lottus-appbox VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Svg)
find_package(KF6WindowSystem REQUIRED)

qt_add_executable(lottus-appbox
    src/main.cpp
    src/AppBoxBridge.h
    src/AppBoxBridge.cpp
)

qt_add_resources(lottus-appbox "lottus_appbox_qml"
    PREFIX "/LottusAppBox"
    FILES
        qml/Main.qml
)

target_include_directories(lottus-appbox PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../../common/qt
)

target_link_libraries(lottus-appbox PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    KF6::WindowSystem
)

install(TARGETS lottus-appbox RUNTIME DESTINATION bin)
