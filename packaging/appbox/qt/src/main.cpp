// LottusOS 1.0 Obsidian — Native Qt 6 / QML Lottus AppBox Entrypoint
// Uses native KWin / Aurorae window chrome (WhiteSur-dark, ButtonsOnRight=XIA).
// Supports drag-and-drop, FileDialog selection, Dolphin double-click (`lottus-appbox %U`),
// and headless `--smoke-test`.

#include <QCommandLineParser>
#include <QCoreApplication>
#include <QFont>
#include <QGuiApplication>
#include <QIcon>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQmlError>
#include <QQuickStyle>
#include <QTimer>
#include <QUrl>
#include <iostream>

#include "AppBoxBridge.h"
#include "LottusGlassWindow.h"

int main(int argc, char *argv[]) {
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QGuiApplication app(argc, argv);
    app.setOrganizationName(QStringLiteral("LottusOS"));
    app.setOrganizationDomain(QStringLiteral("lottusos.org"));
    app.setApplicationName(QStringLiteral("lottus-appbox"));
    app.setApplicationDisplayName(QStringLiteral("Lottus AppBox"));
    app.setApplicationVersion(QStringLiteral("1.0.0"));
    app.setDesktopFileName(QStringLiteral("lottus-appbox"));
    app.setWindowIcon(QIcon::fromTheme(QStringLiteral("lottus-appbox")));
    app.setFont(QFont(QStringLiteral("SF Pro Rounded"), 10));

    QCommandLineParser parser;
    parser.setApplicationDescription(
        QStringLiteral("Lottus AppBox — Instalador e Gerenciador Nativo de AppImage do LottusOS 1.0 Obsidian"));
    parser.addHelpOption();
    parser.addVersionOption();
    QCommandLineOption smokeOpt(
        QStringLiteral("smoke-test"),
        QStringLiteral("Carrega a interface QML em modo headless e encerra com código 0."));
    parser.addOption(smokeOpt);
    parser.addPositionalArgument(
        QStringLiteral("file"),
        QStringLiteral("Arquivo .AppImage opcional passado pelo Dolphin ou linha de comando."),
        QStringLiteral("[arquivo.AppImage]"));
    parser.process(app);

    const bool smokeTest = parser.isSet(smokeOpt);
    const QStringList positional = parser.positionalArguments();

    const bool liquidGlass = !smokeTest && lottus::glass::readLiquidGlassPreference();

    AppBoxBridge bridge;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("appbox"), &bridge);
    engine.rootContext()->setContextProperty(QStringLiteral("smokeTestMode"), smokeTest);
    engine.rootContext()->setContextProperty(QStringLiteral("liquidGlassEnabled"), liquidGlass);

    bool hadQmlWarnings = false;
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::warnings,
        &app,
        [&hadQmlWarnings](const QList<QQmlError> &warnings) {
            for (const auto &w : warnings) {
                std::cerr << "[lottus-appbox QML] " << w.toString().toStdString() << '\n';
                hadQmlWarnings = true;
            }
        });

    const QUrl mainUrl(QStringLiteral("qrc:/LottusAppBox/qml/Main.qml"));
    engine.load(mainUrl);
    if (engine.rootObjects().isEmpty()) {
        std::cerr << "ERROR: Failed to instantiate Lottus AppBox QML root window.\n";
        return 1;
    }

    lottus::glass::applyToRootObjects(engine.rootObjects(), liquidGlass, smokeTest);

    if (smokeTest) {
        if (hadQmlWarnings) {
            std::cerr << "ERROR: QML warnings encountered during --smoke-test.\n";
            return 1;
        }
        std::cout << "lottus-appbox smoke-test: OK\n";
        return 0;
    }

    QTimer::singleShot(30, &bridge, [&bridge, positional]() {
        bridge.loadApps();
        if (!positional.isEmpty()) {
            bridge.inspectFile(positional.first());
        }
    });

    return app.exec();
}
