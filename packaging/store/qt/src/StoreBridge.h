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
    Q_PROPERTY(int curatedTotal READ curatedTotal NOTIFY catalogChanged)
    Q_PROPERTY(int localAppstreamApps READ localAppstreamApps NOTIFY catalogChanged)
    Q_PROPERTY(bool refreshingCatalog READ refreshingCatalog NOTIFY catalogChanged)

    Q_PROPERTY(QVariantList popularApps READ popularApps NOTIFY popularChanged)
    Q_PROPERTY(bool popularLoading READ popularLoading NOTIFY popularChanged)
    Q_PROPERTY(int popularPage READ popularPage NOTIFY popularChanged)
    Q_PROPERTY(int popularTotalPages READ popularTotalPages NOTIFY popularChanged)
    Q_PROPERTY(int flathubTotalApps READ flathubTotalApps NOTIFY popularChanged)
    Q_PROPERTY(bool popularHasMore READ popularHasMore NOTIFY popularChanged)
    Q_PROPERTY(QString popularNotice READ popularNotice NOTIFY popularChanged)

    Q_PROPERTY(QVariantList categoryApps READ categoryApps NOTIFY categoryBrowseChanged)
    Q_PROPERTY(bool categoryLoading READ categoryLoading NOTIFY categoryBrowseChanged)
    Q_PROPERTY(int categoryPage READ categoryPage NOTIFY categoryBrowseChanged)
    Q_PROPERTY(int categoryTotalPages READ categoryTotalPages NOTIFY categoryBrowseChanged)
    Q_PROPERTY(int categoryTotalHits READ categoryTotalHits NOTIFY categoryBrowseChanged)
    Q_PROPERTY(bool categoryHasMore READ categoryHasMore NOTIFY categoryBrowseChanged)
    Q_PROPERTY(QString categoryNotice READ categoryNotice NOTIFY categoryBrowseChanged)

    Q_PROPERTY(QVariantList searchResults READ searchResults NOTIFY searchChanged)
    Q_PROPERTY(QString searchNotice READ searchNotice NOTIFY searchChanged)
    Q_PROPERTY(bool searching READ searching NOTIFY searchChanged)
    Q_PROPERTY(int searchPage READ searchPage NOTIFY searchChanged)
    Q_PROPERTY(int searchTotalPages READ searchTotalPages NOTIFY searchChanged)
    Q_PROPERTY(bool searchHasMore READ searchHasMore NOTIFY searchChanged)

    Q_PROPERTY(bool detailVisible READ detailVisible NOTIFY detailChanged)
    Q_PROPERTY(bool detailLoading READ detailLoading NOTIFY detailChanged)
    Q_PROPERTY(QVariantMap detailData READ detailData NOTIFY detailChanged)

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

    Q_PROPERTY(QVariantList harmonizerApps READ harmonizerApps NOTIFY harmonizerChanged)
    Q_PROPERTY(int harmonizerManagedCount READ harmonizerManagedCount NOTIFY harmonizerChanged)
    Q_PROPERTY(int harmonizerCuratedCount READ harmonizerCuratedCount NOTIFY harmonizerChanged)
    Q_PROPERTY(bool harmonizerLoading READ harmonizerLoading NOTIFY harmonizerChanged)
    Q_PROPERTY(QString harmonizerNotice READ harmonizerNotice NOTIFY harmonizerChanged)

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
    int curatedTotal() const { return m_curatedTotal; }
    int localAppstreamApps() const { return m_localAppstreamApps; }
    bool refreshingCatalog() const { return m_refreshingCatalog; }

    QVariantList popularApps() const { return m_popularApps; }
    bool popularLoading() const { return m_popularLoading; }
    int popularPage() const { return m_popularPage; }
    int popularTotalPages() const { return m_popularTotalPages; }
    int flathubTotalApps() const { return m_flathubTotalApps; }
    bool popularHasMore() const { return m_popularHasMore; }
    QString popularNotice() const { return m_popularNotice; }

    QVariantList categoryApps() const { return m_categoryApps; }
    bool categoryLoading() const { return m_categoryLoading; }
    int categoryPage() const { return m_categoryPage; }
    int categoryTotalPages() const { return m_categoryTotalPages; }
    int categoryTotalHits() const { return m_categoryTotalHits; }
    bool categoryHasMore() const { return m_categoryHasMore; }
    QString categoryNotice() const { return m_categoryNotice; }

    QVariantList searchResults() const { return m_searchResults; }
    QString searchNotice() const { return m_searchNotice; }
    bool searching() const { return m_searching; }
    int searchPage() const { return m_searchPage; }
    int searchTotalPages() const { return m_searchTotalPages; }
    bool searchHasMore() const { return m_searchHasMore; }

    bool detailVisible() const { return m_detailVisible; }
    bool detailLoading() const { return m_detailLoading; }
    QVariantMap detailData() const { return m_detailData; }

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

    QVariantList harmonizerApps() const { return m_harmonizerApps; }
    int harmonizerManagedCount() const { return m_harmonizerManagedCount; }
    int harmonizerCuratedCount() const { return m_harmonizerCuratedCount; }
    bool harmonizerLoading() const { return m_harmonizerLoading; }
    QString harmonizerNotice() const { return m_harmonizerNotice; }

    bool busy() const { return m_busy; }
    int taskProgress() const { return m_taskProgress; }
    QString taskMessage() const { return m_taskMessage; }
    QString statusBanner() const { return m_statusBanner; }
    bool statusError() const { return m_statusError; }

    Q_INVOKABLE void initialize();
    Q_INVOKABLE void loadCatalog();
    Q_INVOKABLE void refreshCatalog();
    Q_INVOKABLE void loadPopular(int page = 1, bool append = false);
    Q_INVOKABLE void loadCategoryBrowse(const QString &category, const QString &sourceFilter, int page = 1, bool append = false);
    Q_INVOKABLE void runSearch(const QString &query, const QString &sourceFilter, bool includeAur = false, int page = 1, bool append = false);
    Q_INVOKABLE void openAppDetail(const QVariantMap &appCard);
    Q_INVOKABLE void closeAppDetail();
    Q_INVOKABLE void loadInstalled();
    Q_INVOKABLE void loadGamingStatus(bool online = true);
    Q_INVOKABLE void loadUpdates(bool online = true);
    Q_INVOKABLE void loadHistory();
    Q_INVOKABLE void loadHarmonizerApps();
    Q_INVOKABLE void applyHarmonizerProfile(
        const QString &appId,
        const QString &backend,
        const QString &scale,
        const QString &appearance);
    Q_INVOKABLE void resetHarmonizerProfile(const QString &appId);

    Q_INVOKABLE void installApp(const QString &source, const QString &id);
    Q_INVOKABLE void removeApp(const QString &source, const QString &id);
    Q_INVOKABLE void launchApp(const QString &source, const QString &id);
    Q_INVOKABLE void installRunner(const QString &family, const QString &tag, const QString &launcher);
    Q_INVOKABLE void removeRunner(const QString &launcher, const QString &name);
    Q_INVOKABLE void applyUpdates(const QString &layer);
    Q_INVOKABLE void openUpdateCenter();
    Q_INVOKABLE void openAppBox();
    Q_INVOKABLE void cancelActiveTask();

signals:
    void catalogChanged();
    void popularChanged();
    void categoryBrowseChanged();
    void searchChanged();
    void detailChanged();
    void installedChanged();
    void gamingChanged();
    void updatesChanged();
    void historyChanged();
    void harmonizerChanged();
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
    int m_curatedTotal = 0;
    int m_localAppstreamApps = 0;
    bool m_refreshingCatalog = false;

    QVariantList m_popularApps;
    bool m_popularLoading = false;
    int m_popularPage = 1;
    int m_popularTotalPages = 1;
    int m_flathubTotalApps = 0;
    bool m_popularHasMore = false;
    QString m_popularNotice = QStringLiteral("Carregando catálogo completo do Flathub e avaliações ODRS...");

    QVariantList m_categoryApps;
    bool m_categoryLoading = false;
    int m_categoryPage = 1;
    int m_categoryTotalPages = 1;
    int m_categoryTotalHits = 0;
    bool m_categoryHasMore = false;
    QString m_categoryNotice;

    QVariantList m_searchResults;
    QString m_searchNotice = QStringLiteral("Digite o nome de um aplicativo ou pacote para buscar em Flathub, Arch/CachyOS e AUR (opt-in).");
    bool m_searching = false;
    int m_searchPage = 1;
    int m_searchTotalPages = 1;
    bool m_searchHasMore = false;

    bool m_detailVisible = false;
    bool m_detailLoading = false;
    QVariantMap m_detailData;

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

    QVariantList m_harmonizerApps;
    int m_harmonizerManagedCount = 0;
    int m_harmonizerCuratedCount = 0;
    bool m_harmonizerLoading = false;
    QString m_harmonizerNotice = QStringLiteral("Carregando aplicativos instalados para o Lottus App Harmonizer...");

    QProcess *m_activeTask = nullptr;
    QByteArray m_streamBuffer;
    bool m_busy = false;
    int m_taskProgress = 0;
    QString m_taskMessage;
    QString m_statusBanner = QStringLiteral("Pronto • Lottus Store 1.0 Obsidian");
    bool m_statusError = false;
    bool m_cancelled = false;
};
