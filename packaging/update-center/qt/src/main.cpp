// LottusOS 1.0 Obsidian — Native Qt 6 / QML Lottus Update Center Entrypoint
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
#include "UpdateBridge.h"

int main(int argc, char *argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("lottus-update-center"));
    app.setApplicationDisplayName(QStringLiteral("Lottus Update Center"));
    app.setApplicationVersion(QStringLiteral("1.0.0"));
    app.setOrganizationName(QStringLiteral("LottusOS"));
    app.setDesktopFileName(QStringLiteral("lottus-update-center"));

    QFont defaultFont(QStringLiteral("SF Pro Rounded"));
    defaultFont.setPointSize(10);
    app.setFont(defaultFont);
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("lottus-store")));

    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QCommandLineParser parser;
    parser.setApplicationDescription(
        QStringLiteral("Lottus Update Center — Atualizações em 4 Camadas, Snapshots Btrfs e Saúde do Sistema"));
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption smokeOpt(
        QStringLiteral("smoke-test"),
        QStringLiteral("Carrega a interface QML em modo headless e encerra com código 0."));
    parser.addOption(smokeOpt);
    parser.process(app);
    const bool smokeTest = parser.isSet(smokeOpt);

    const bool liquidGlass = !smokeTest && lottus::glass::readLiquidGlassPreference();

    UpdateBridge bridge;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("updateBridge"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeTestMode"), smokeTest);
    engine.rootContext()->setContextProperty(QStringLiteral("liquidGlassEnabled"), liquidGlass);

    const QUrl mainUrl(QStringLiteral("qrc:/LottusUpdateCenter/qml/Main.qml"));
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

    lottus::glass::applyToRootObjects(engine.rootObjects(), liquidGlass, smokeTest);

    if (smokeTest) {
        QTimer::singleShot(120, &app, []() {
            qInfo("lottus-update-center smoke-test: OK");
            QCoreApplication::exit(0);
        });
    } else {
        QTimer::singleShot(40, &bridge, &UpdateBridge::refreshAll);
    }

    return app.exec();
}
