#pragma once

#include <QObject>
#include <QProcess>
#include <QString>
#include <QStringList>
#include <QVariantList>
#include <QVariantMap>
#include <functional>

// Asynchronous Qt 6 bridge connecting the native QML storefront to `/usr/bin/lottus-store-backend`.
// Security: NEVER runs as root, NEVER uses shell strings — strictly `QProcess::start(program, argv)`.
class StoreBridge : public QObject {
    Q_OBJECT

    Q_PROPERTY(QVariantList apps READ apps NOTIFY catalogChanged)
    Q_PROPERTY(QVariantList categories READ categories NOTIFY catalogChanged)
    Q_PROPERTY(bool isLiveIso READ isLiveIso NOTIFY catalogChanged)
    Q_PROPERTY(bool hasBtrfsSnapper READ hasBtrfsSnapper NOTIFY catalogChanged)
    Q_PROPERTY(QString lottusRepoStatus READ lottusRepoStatus NOTIFY catalogChanged)

    Q_PROPERTY(QVariantList searchResults READ searchResults NOTIFY searchChanged)
    Q_PROPERTY(QString searchNotice READ searchNotice NOTIFY searchChanged)
    Q_PROPERTY(bool searching READ searching NOTIFY searchChanged)

    Q_PROPERTY(QVariantList installedApps READ installedApps NOTIFY installedChanged)
    Q_PROPERTY(QVariantList installedRunners READ installedRunners NOTIFY installedChanged)

    Q_PROPERTY(QVariantMap gamingStack READ gamingStack NOTIFY gamingChanged)
    Q_PROPERTY(QVariantList launchers READ launchers NOTIFY gamingChanged)
    Q_PROPERTY(QVariantList geProtonReleases READ geProtonReleases NOTIFY gamingChanged)
    Q_PROPERTY(QVariantList protonCachyosReleases READ protonCachyosReleases NOTIFY gamingChanged)
    Q_PROPERTY(QString gamingNotice READ gamingNotice NOTIFY gamingChanged)
    Q_PROPERTY(bool gamingLoading READ gamingLoading NOTIFY gamingChanged)

    Q_PROPERTY(QVariantList updateLayers READ updateLayers NOTIFY updatesChanged)
    Q_PROPERTY(int totalUpdates READ totalUpdates NOTIFY updatesChanged)
    Q_PROPERTY(int actionableUpdates READ actionableUpdates NOTIFY updatesChanged)
    Q_PROPERTY(QString updateNotice READ updateNotice NOTIFY updatesChanged)
    Q_PROPERTY(bool updatesLoading READ updatesLoading NOTIFY updatesChanged)
    Q_PROPERTY(QVariantList updateHistory READ updateHistory NOTIFY historyChanged)

    Q_PROPERTY(bool busy READ busy NOTIFY taskChanged)
    Q_PROPERTY(int taskProgress READ taskProgress NOTIFY taskChanged)
    Q_PROPERTY(QString taskMessage READ taskMessage NOTIFY taskChanged)
    Q_PROPERTY(QString statusBanner READ statusBanner NOTIFY taskChanged)
    Q_PROPERTY(bool statusError READ statusError NOTIFY taskChanged)

public:
    explicit StoreBridge(QObject *parent = nullptr);
    ~StoreBridge() override;

    QVariantList apps() const { return m_apps; }
    QVariantList categories() const { return m_categories; }
    bool isLiveIso() const { return m_isLiveIso; }
    bool hasBtrfsSnapper() const { return m_hasBtrfsSnapper; }
    QString lottusRepoStatus() const { return m_lottusRepoStatus; }

    QVariantList searchResults() const { return m_searchResults; }
    QString searchNotice() const { return m_searchNotice; }
    bool searching() const { return m_searching; }

    QVariantList installedApps() const { return m_installedApps; }
    QVariantList installedRunners() const { return m_installedRunners; }

    QVariantMap gamingStack() const { return m_gamingStack; }
    QVariantList launchers() const { return m_launchers; }
    QVariantList geProtonReleases() const { return m_geProtonReleases; }
    QVariantList protonCachyosReleases() const { return m_protonCachyosReleases; }
    QString gamingNotice() const { return m_gamingNotice; }
    bool gamingLoading() const { return m_gamingLoading; }

    QVariantList updateLayers() const { return m_updateLayers; }
    int totalUpdates() const { return m_totalUpdates; }
    int actionableUpdates() const { return m_actionableUpdates; }
    QString updateNotice() const { return m_updateNotice; }
    bool updatesLoading() const { return m_updatesLoading; }
    QVariantList updateHistory() const { return m_updateHistory; }

    bool busy() const { return m_busy; }
    int taskProgress() const { return m_taskProgress; }
    QString taskMessage() const { return m_taskMessage; }
    QString statusBanner() const { return m_statusBanner; }
    bool statusError() const { return m_statusError; }

    Q_INVOKABLE void initialize();
    Q_INVOKABLE void loadCatalog();
    Q_INVOKABLE void runSearch(const QString &query, const QString &sourceFilter);
    Q_INVOKABLE void loadInstalled();
    Q_INVOKABLE void loadGamingStatus(bool online = true);
    Q_INVOKABLE void loadUpdates(bool online = true);
    Q_INVOKABLE void loadHistory();

    Q_INVOKABLE void installApp(const QString &source, const QString &id);
    Q_INVOKABLE void removeApp(const QString &source, const QString &id);
    Q_INVOKABLE void launchApp(const QString &source, const QString &id);
    Q_INVOKABLE void installRunner(const QString &family, const QString &tag, const QString &launcher);
    Q_INVOKABLE void removeRunner(const QString &launcher, const QString &name);
    Q_INVOKABLE void applyUpdates(const QString &layer);
    Q_INVOKABLE void cancelActiveTask();

signals:
    void catalogChanged();
    void searchChanged();
    void installedChanged();
    void gamingChanged();
    void updatesChanged();
    void historyChanged();
    void taskChanged();

private:
    QString resolveBackendPath() const;
    void runJsonQuery(const QStringList &args, const std::function<void(const QByteArray &, bool)> &onDone);
    void startStreamingTask(const QStringList &args, const QString &initialMessage);
    void handleStreamLine(const QByteArray &line);

    QString m_backendPath;
    QVariantList m_apps;
    QVariantList m_categories;
    bool m_isLiveIso = false;
    bool m_hasBtrfsSnapper = false;
    QString m_lottusRepoStatus = QStringLiteral("coming_soon");

    QVariantList m_searchResults;
    QString m_searchNotice = QStringLiteral("Digite o nome de um aplicativo ou pacote para buscar.");
    bool m_searching = false;

    QVariantList m_installedApps;
    QVariantList m_installedRunners;

    QVariantMap m_gamingStack;
    QVariantList m_launchers;
    QVariantList m_geProtonReleases;
    QVariantList m_protonCachyosReleases;
    QString m_gamingNotice = QStringLiteral("Carregando status de Gaming, Proton-GE e Proton-CachyOS...");
    bool m_gamingLoading = false;

    QVariantList m_updateLayers;
    int m_totalUpdates = 0;
    int m_actionableUpdates = 0;
    QString m_updateNotice = QStringLiteral("Verificando atualizações em todas as 4 camadas...");
    bool m_updatesLoading = false;
    QVariantList m_updateHistory;

    QProcess *m_activeTask = nullptr;
    QByteArray m_streamBuffer;
    bool m_busy = false;
    int m_taskProgress = 0;
    QString m_taskMessage;
    QString m_statusBanner = QStringLiteral("Pronto • Lottus Store 1.0 Obsidian");
    bool m_statusError = false;
    bool m_cancelled = false;
};
