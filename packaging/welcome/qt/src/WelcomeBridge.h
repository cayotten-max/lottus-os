#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>

class WelcomeBridge : public QObject {
    Q_OBJECT

    Q_PROPERTY(bool loading READ loading NOTIFY stateChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY stateChanged)
    Q_PROPERTY(bool isLiveIso READ isLiveIso NOTIFY stateChanged)
    Q_PROPERTY(bool finished READ finished NOTIFY stateChanged)
    Q_PROPERTY(int progress READ progress NOTIFY stateChanged)
    Q_PROPERTY(QString statusMessage READ statusMessage NOTIFY stateChanged)
    Q_PROPERTY(QString timezone READ timezone WRITE setTimezone NOTIFY stateChanged)
    Q_PROPERTY(QString defaultVideoPlayer READ defaultVideoPlayer WRITE setDefaultVideoPlayer NOTIFY stateChanged)
    Q_PROPERTY(QString defaultMusicPlayer READ defaultMusicPlayer WRITE setDefaultMusicPlayer NOTIFY stateChanged)
    Q_PROPERTY(int selectedVideoCount READ selectedVideoCount NOTIFY stateChanged)
    Q_PROPERTY(int selectedMusicCount READ selectedMusicCount NOTIFY stateChanged)
    Q_PROPERTY(QVariantList timezones READ timezones NOTIFY stateChanged)
    Q_PROPERTY(QVariantList videoItems READ videoItems NOTIFY stateChanged)
    Q_PROPERTY(QVariantList musicItems READ musicItems NOTIFY stateChanged)
    Q_PROPERTY(QVariantList gamingItems READ gamingItems NOTIFY stateChanged)
    Q_PROPERTY(QVariantList devAiItems READ devAiItems NOTIFY stateChanged)
    Q_PROPERTY(QVariantList presets READ presets NOTIFY stateChanged)
    Q_PROPERTY(QStringList selectedIds READ selectedIds NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap plan READ plan NOTIFY stateChanged)
    Q_PROPERTY(QVariantMap gamingPro READ gamingPro NOTIFY stateChanged)
    Q_PROPERTY(QString visualThemeMode READ visualThemeMode NOTIFY stateChanged)
    Q_PROPERTY(QString visualThemeSummary READ visualThemeSummary NOTIFY stateChanged)
    Q_PROPERTY(bool liquidGlassEnabled READ liquidGlassEnabled NOTIFY stateChanged)

public:
    explicit WelcomeBridge(QObject *parent = nullptr);
    ~WelcomeBridge() override;

    bool loading() const { return m_loading; }
    bool busy() const { return m_busy; }
    bool isLiveIso() const { return m_isLiveIso; }
    bool finished() const { return m_finished; }
    int progress() const { return m_progress; }
    QString statusMessage() const { return m_statusMessage; }
    QString timezone() const { return m_timezone; }
    QString defaultVideoPlayer() const { return m_defaultVideo; }
    QString defaultMusicPlayer() const { return m_defaultMusic; }
    int selectedVideoCount() const;
    int selectedMusicCount() const;
    QVariantList timezones() const { return m_timezones; }
    QVariantList videoItems() const { return m_videoItems; }
    QVariantList musicItems() const { return m_musicItems; }
    QVariantList gamingItems() const { return m_gamingItems; }
    QVariantList devAiItems() const { return m_devAiItems; }
    QVariantList presets() const { return m_presets; }
    QStringList selectedIds() const { return m_selectedIds; }
    QVariantMap plan() const { return m_plan; }
    QVariantMap gamingPro() const { return m_gamingPro; }
    QString visualThemeMode() const { return m_visualThemeMode; }
    QString visualThemeSummary() const { return m_visualThemeSummary; }
    bool liquidGlassEnabled() const { return m_visualThemeMode != QStringLiteral("obsidian-solid"); }

    void setInitialLiquidGlass(bool enabled);

    void setTimezone(const QString &tz);
    void setDefaultVideoPlayer(const QString &id);
    void setDefaultMusicPlayer(const QString &id);

    Q_INVOKABLE void loadCatalog();
    Q_INVOKABLE bool isSelected(const QString &id) const;
    Q_INVOKABLE void toggleItem(const QString &id);
    Q_INVOKABLE void applyPreset(const QString &slug);
    Q_INVOKABLE void refreshPlan();
    Q_INVOKABLE void applyChanges();
    Q_INVOKABLE void cancelApply();
    Q_INVOKABLE void skipWelcome();
    Q_INVOKABLE void exportProfile(const QString &pathOrUrl);
    Q_INVOKABLE void importProfile(const QString &pathOrUrl);
    Q_INVOKABLE void openKScreen();
    Q_INVOKABLE void openUpdateCenter();
    Q_INVOKABLE void openExternalUrl(const QString &url);
    Q_INVOKABLE void setGamingMode(const QString &mode);
    Q_INVOKABLE void copyGameRunCommand();
    Q_INVOKABLE void refreshVisualTheme();
    Q_INVOKABLE void setVisualThemeMode(const QString &mode);

signals:
    void stateChanged();
    void toastMessage(const QString &message, bool isError);
    void visualThemeModeChanged(bool liquidGlass);

private:
    QString resolveBackendBinary() const;
    QString resolveLottusCliBinary() const;
    QString writeTempProfileJson() const;
    void normalizeMediaDefaults();
    QVariantMap buildProfileMap() const;

    bool m_loading = false;
    bool m_busy = false;
    bool m_isLiveIso = false;
    bool m_finished = false;
    int m_progress = 0;
    QString m_statusMessage = QStringLiteral("Pronto para configurar seu LottusOS 1.0 Obsidian.");
    QString m_timezone = QStringLiteral("America/Cuiaba");
    QString m_defaultVideo = QStringLiteral("haruna");
    QString m_defaultMusic = QStringLiteral("elisa");
    QVariantList m_timezones;
    QVariantList m_videoItems;
    QVariantList m_musicItems;
    QVariantList m_gamingItems;
    QVariantList m_devAiItems;
    QVariantList m_presets;
    QStringList m_selectedIds = {QStringLiteral("haruna"), QStringLiteral("elisa")};
    QVariantMap m_plan;
    QVariantMap m_gamingPro;
    QString m_visualThemeMode = QStringLiteral("liquid-glass");
    QString m_visualThemeSummary = QStringLiteral(
        "Lottus-LiquidGlass-Obsidian · Blur + Contraste nativos KWin · Direct Scanout intacto");
    QProcess *m_activeProcess = nullptr;
};
