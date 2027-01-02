#pragma once

// LottusOS 1.0 Obsidian — Native KWin 6 Liquid Glass Window Helper
// Applies KF6WindowSystem KWindowEffects::enableBlurBehind + background contrast
// when the active Plasma theme is Lottus-LiquidGlass-Obsidian, and cleanly falls
// back to opaque Obsidian Solid when Lottus-Obsidian-Solid or offscreen smoke-test
// is active. Zero external KWin C++ plugins required.

#include <KWindowEffects>
#include <QDir>
#include <QFile>
#include <QGuiApplication>
#include <QList>
#include <QObject>
#include <QStandardPaths>
#include <QString>
#include <QStringList>
#include <QTextStream>
#include <QWindow>

namespace lottus::glass {

inline QString readActivePlasmaThemeName() {
    const QString env = qEnvironmentVariable("LOTTUS_VISUAL_THEME").trimmed().toLower();
    if (env == QStringLiteral("obsidian-solid") || env == QStringLiteral("solid")) {
        return QStringLiteral("Lottus-Obsidian-Solid");
    }
    if (env == QStringLiteral("liquid-glass") || env == QStringLiteral("glass")) {
        return QStringLiteral("Lottus-LiquidGlass-Obsidian");
    }

    const QStringList candidates = {
        QStandardPaths::writableLocation(QStandardPaths::ConfigLocation) + QStringLiteral("/plasmarc"),
        QDir::homePath() + QStringLiteral("/.config/plasmarc"),
        QStringLiteral("/etc/skel/.config/plasmarc"),
    };

    for (const QString &path : candidates) {
        QFile file(path);
        if (!file.open(QIODevice::ReadOnly | QIODevice::Text)) {
            continue;
        }
        QTextStream in(&file);
        bool inThemeGroup = false;
        while (!in.atEnd()) {
            const QString line = in.readLine().trimmed();
            if (line.isEmpty() || line.startsWith(QLatin1Char('#')) || line.startsWith(QLatin1Char(';'))) {
                continue;
            }
            if (line.startsWith(QLatin1Char('[')) && line.endsWith(QLatin1Char(']'))) {
                inThemeGroup = (line == QStringLiteral("[Theme]"));
                continue;
            }
            if (inThemeGroup && line.startsWith(QStringLiteral("name="))) {
                const QString value = line.mid(5).trimmed();
                if (!value.isEmpty()) {
                    return value;
                }
            }
        }
    }

    return QStringLiteral("Lottus-LiquidGlass-Obsidian");
}

inline bool readLiquidGlassPreference() {
    const QString theme = readActivePlasmaThemeName();
    return theme.compare(QStringLiteral("Lottus-Obsidian-Solid"), Qt::CaseInsensitive) != 0;
}

inline void applyWindowGlass(QWindow *window, bool enable, bool smokeTest) {
    if (!window || smokeTest) {
        return;
    }
    if (QGuiApplication::platformName() == QStringLiteral("offscreen")) {
        return;
    }
    KWindowEffects::enableBlurBehind(window, enable);
    if (enable) {
        KWindowEffects::enableBackgroundContrast(window, true, 0.94, 0.88, 1.20);
    } else {
        KWindowEffects::enableBackgroundContrast(window, false);
    }
}

inline void applyToRootObjects(const QList<QObject *> &roots, bool enable, bool smokeTest) {
    for (QObject *obj : roots) {
        if (auto *win = qobject_cast<QWindow *>(obj)) {
            applyWindowGlass(win, enable, smokeTest);
        }
    }
}

}  // namespace lottus::glass
