#include "LottusGlassWindow.h"
#include "StoreBridge.h"

#include <QFont>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQmlError>
#include <QQuickStyle>
#include <QStringList>
#include <iostream>

int main(int argc, char *argv[]) {
    // Use clean Basic controls with custom LottusOS Big Sur Purple styling and SF Pro Rounded typography.
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QGuiApplication app(argc, argv);
    app.setOrganizationName(QStringLiteral("LottusOS"));
    app.setOrganizationDomain(QStringLiteral("lottusos.org"));
    app.setApplicationName(QStringLiteral("lottus-store"));
    app.setApplicationDisplayName(QStringLiteral("Lottus Store"));
    // Wayland xdg-shell app_id matches lottus-store.desktop & /usr/share/icons/hicolor/scalable/apps/lottus-store.svg
    app.setDesktopFileName(QStringLiteral("lottus-store"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("lottus-store")));
    app.setFont(QFont(QStringLiteral("SF Pro Rounded"), 10));

    const QStringList args = app.arguments();
    const bool smokeTest = args.contains(QStringLiteral("--smoke-test"));

    const bool liquidGlass = !smokeTest && lottus::glass::readLiquidGlassPreference();

    StoreBridge bridge;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("store"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeTestMode"), smokeTest);
    engine.rootContext()->setContextProperty(QStringLiteral("liquidGlassEnabled"), liquidGlass);

    bool hadQmlWarnings = false;
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::warnings,
        &app,
        [&hadQmlWarnings](const QList<QQmlError> &warnings) {
            for (const auto &w : warnings) {
                std::cerr << "[lottus-store QML] " << w.toString().toStdString() << '\n';
                hadQmlWarnings = true;
            }
        });

    engine.load(QUrl(QStringLiteral("qrc:/LottusStore/qml/Main.qml")));
    if (engine.rootObjects().isEmpty()) {
        std::cerr << "ERROR: Failed to instantiate Lottus Store QML root window.\n";
        return 1;
    }

    lottus::glass::applyToRootObjects(engine.rootObjects(), liquidGlass, smokeTest);

    if (smokeTest) {
        if (hadQmlWarnings) {
            std::cerr << "ERROR: QML warnings encountered during --smoke-test.\n";
            return 1;
        }
        std::cout << "lottus-store smoke-test: OK\n";
        return 0;
    }

    bridge.initialize();
    return app.exec();
}
