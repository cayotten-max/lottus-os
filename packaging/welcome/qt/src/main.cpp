// LottusOS 1.0 Obsidian — Native Qt 6 / QML Lottus Welcome Entrypoint
// Uses native KWin / Aurorae window chrome (WhiteSur-dark, ButtonsOnRight=XIA).

#include <QCommandLineParser>
#include <QCoreApplication>
#include <QFont>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QTimer>
#include <QUrl>

#include "LottusGlassWindow.h"
#include "WelcomeBridge.h"

int main(int argc, char *argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("lottus-welcome"));
    app.setApplicationDisplayName(QStringLiteral("Lottus Welcome"));
    app.setApplicationVersion(QStringLiteral("1.0.0"));
    app.setOrganizationName(QStringLiteral("LottusOS"));
    app.setDesktopFileName(QStringLiteral("lottus-welcome"));

    QFont defaultFont(QStringLiteral("SF Pro Rounded"));
    defaultFont.setPointSize(10);
    app.setFont(defaultFont);
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("lottus-store")));

    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QCommandLineParser parser;
    parser.setApplicationDescription(
        QStringLiteral("Lottus Welcome — Assistente de Primeiro Boot do LottusOS 1.0 Obsidian"));
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption smokeOpt(
        QStringLiteral("smoke-test"),
        QStringLiteral("Carrega a interface QML em modo headless e encerra com código 0."));
    parser.addOption(smokeOpt);
    parser.process(app);
    const bool smokeTest = parser.isSet(smokeOpt);

    const bool initialGlass = !smokeTest && lottus::glass::readLiquidGlassPreference();

    WelcomeBridge bridge;
    bridge.setInitialLiquidGlass(initialGlass);
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("welcomeBridge"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeTestMode"), smokeTest);
    engine.rootContext()->setContextProperty(QStringLiteral("liquidGlassEnabled"), initialGlass);

    const QUrl mainUrl(QStringLiteral("qrc:/LottusWelcome/qml/Main.qml"));
    QObject::connect(
        &engine, &QQmlApplicationEngine::objectCreated, &app,
        [mainUrl](QObject *obj, const QUrl &objUrl) {
            if (!obj && mainUrl == objUrl) {
                QCoreApplication::exit(1);
            }
        },
        Qt::QueuedConnection);

    engine.load(mainUrl);
    if (engine.rootObjects().isEmpty()) {
        return 1;
    }

    lottus::glass::applyToRootObjects(engine.rootObjects(), initialGlass, smokeTest);
    QObject::connect(
        &bridge, &WelcomeBridge::visualThemeModeChanged, &app,
        [&engine, smokeTest](bool enableGlass) {
            engine.rootContext()->setContextProperty(
                QStringLiteral("liquidGlassEnabled"), !smokeTest && enableGlass);
            lottus::glass::applyToRootObjects(engine.rootObjects(), enableGlass, smokeTest);
        });

    if (smokeTest) {
        QTimer::singleShot(120, &app, []() {
            qInfo("lottus-welcome smoke-test: OK");
            QCoreApplication::exit(0);
        });
    } else {
        QTimer::singleShot(40, &bridge, &WelcomeBridge::loadCatalog);
    }

    return app.exec();
}
