cmake_minimum_required(VERSION 3.22)
project(lottus-store VERSION 1.0.0 LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick QuickControls2 Svg)
find_package(KF6WindowSystem REQUIRED)

qt_add_executable(lottus-store
    src/main.cpp
    src/StoreBridge.h
    src/StoreBridge.cpp
)

qt_add_resources(lottus-store "lottus_store_qml"
    PREFIX "/LottusStore"
    FILES
        qml/Main.qml
        qml/AppCard.qml
        qml/AppDetailView.qml
        qml/GamingTab.qml
        qml/UpdatesTab.qml
        qml/HarmonizerTab.qml
)

target_include_directories(lottus-store PRIVATE
    ${CMAKE_CURRENT_SOURCE_DIR}/../../common/qt
)

target_link_libraries(lottus-store PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    Qt6::QuickControls2
    Qt6::Svg
    KF6::WindowSystem
)

install(TARGETS lottus-store RUNTIME DESTINATION bin)
