import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Full Application Detail View (sanitized description, cached screenshots, source selector, real ODRS reviews)
ScrollView {
    id: detailRoot

    required property var storeBridge
    property string selectedSource: ""
    property string selectedId: ""

    clip: true
    contentWidth: availableWidth

    readonly property var d: storeBridge.detailData || ({})
    readonly property string effectiveSource: selectedSource !== "" ? selectedSource : (d.active_source || "flatpak")
    readonly property string effectiveId: selectedId !== "" ? selectedId : (d.active_id || d.id || "")

    Connections {
        target: detailRoot.storeBridge
        function onDetailChanged() {
            detailRoot.selectedSource = ""
            detailRoot.selectedId = ""
        }
    }

    function formatDatePt(epochSecs) {
        if (!epochSecs || epochSecs <= 0) return ""
        var dt = new Date(epochSecs * 1000)
        return dt.toLocaleDateString(Qt.locale("pt_BR"), Locale.ShortFormat)
    }

    function starsGlyphs(n) {
        var c = Math.max(1, Math.min(5, n || 0))
        var out = ""
        for (var i = 0; i < 5; i++) {
            out += (i < c) ? "★" : "☆"
        }
        return out
    }

    ColumnLayout {
        width: detailRoot.availableWidth - 28
        x: 14
        y: 14
        spacing: 16

        // Top Navigation Bar
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            Button {
                text: "← Voltar"
                implicitHeight: 34
                leftPadding: 14
                rightPadding: 14
                onClicked: detailRoot.storeBridge.closeAppDetail()
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#2A1D4A" : "#1A122E"
                    border.color: "#3F2B6B"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#F5F0FF"
                    font.pixelSize: 12
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            BusyIndicator {
                visible: detailRoot.storeBridge.detailLoading
                running: detailRoot.storeBridge.detailLoading
                implicitWidth: 22
                implicitHeight: 22
            }

            Text {
                visible: detailRoot.storeBridge.detailLoading
                text: "Carregando descrição completa, screenshots e avaliações ODRS..."
                color: "#B9A8DC"
                font.pixelSize: 12
            }

            Item { Layout.fillWidth: true }
        }

        // Hero Header Card
        Rectangle {
            Layout.fillWidth: true
            radius: 16
            color: "#130D21"
            border.color: "#312154"
            implicitHeight: heroRow.implicitHeight + 32

            RowLayout {
                id: heroRow
                anchors.fill: parent
                anchors.margins: 16
                spacing: 16

                // Sharp 76x76 Icon + Monogram Fallback
                Rectangle {
                    width: 76
                    height: 76
                    radius: 18
                    gradient: Gradient {
                        GradientStop { position: 0.0; color: "#321E5E" }
                        GradientStop { position: 1.0; color: "#1A1130" }
                    }
                    border.color: "#8B5CF6"
                    border.width: 1

                    Image {
                        id: bigIcon
                        anchors.fill: parent
                        anchors.margins: 8
                        source: detailRoot.d.icon_path || ""
                        asynchronous: true
                        cache: true
                        mipmap: true
                        fillMode: Image.PreserveAspectFit
                        visible: status === Image.Ready
                    }

                    Text {
                        anchors.centerIn: parent
                        visible: bigIcon.status !== Image.Ready
                        text: (detailRoot.d.name || "A").slice(0, 1).toUpperCase()
                        color: "#E9D5FF"
                        font.pixelSize: 30
                        font.bold: true
                    }
                }

                ColumnLayout {
                    Layout.fillWidth: true
                    spacing: 4

                    Text {
                        text: detailRoot.d.name || ""
                        color: "#F5F0FF"
                        font.pixelSize: 22
                        font.bold: true
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Text {
                        text: (detailRoot.d.developer || "") + " • " + (detailRoot.d.rating_label || "Sem avaliações")
                        color: "#C4B5FD"
                        font.pixelSize: 13
                        font.bold: true
                    }

                    Text {
                        text: detailRoot.d.summary || ""
                        color: "#D4C8EE"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }

                ColumnLayout {
                    spacing: 8

                    Button {
                        visible: !detailRoot.d.installed && detailRoot.effectiveSource !== "aur"
                        text: "Instalar"
                        enabled: !detailRoot.storeBridge.busy
                        implicitWidth: 132
                        implicitHeight: 38
                        onClicked: detailRoot.storeBridge.installApp(detailRoot.effectiveSource, detailRoot.effectiveId)
                        background: Rectangle {
                            radius: 10
                            color: parent.hovered ? "#A855F7" : "#8B5CF6"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#FFFFFF"
                            font.pixelSize: 13
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    Button {
                        visible: !!detailRoot.d.installed
                        text: "Abrir"
                        enabled: !detailRoot.storeBridge.busy
                        implicitWidth: 132
                        implicitHeight: 36
                        onClicked: detailRoot.storeBridge.launchApp(detailRoot.effectiveSource, detailRoot.effectiveId)
                        background: Rectangle {
                            radius: 10
                            color: parent.hovered ? "#2B1E4D" : "#21163B"
                            border.color: "#4C3580"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#F5F0FF"
                            font.pixelSize: 12
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }

                    Button {
                        visible: !!detailRoot.d.installed && !detailRoot.d.protected
                        text: "Desinstalar"
                        enabled: !detailRoot.storeBridge.busy
                        implicitWidth: 132
                        implicitHeight: 34
                        onClicked: detailRoot.storeBridge.removeApp(detailRoot.effectiveSource, detailRoot.effectiveId)
                        background: Rectangle {
                            radius: 10
                            color: parent.hovered ? "#5B1E31" : "#3A1523"
                            border.color: "#7F1D3A"
                        }
                        contentItem: Text {
                            text: parent.text
                            color: "#FECDD3"
                            font.pixelSize: 12
                            font.bold: true
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                    }
                }
            }
        }

        // AUR Community Caution Banner (when applicable)
        Rectangle {
            visible: Boolean(detailRoot.d.aur_notice)
            Layout.fillWidth: true
            radius: 12
            color: "#3B1E08"
            border.color: "#D97706"
            implicitHeight: aurWarnTxt.implicitHeight + 22

            Text {
                id: aurWarnTxt
                anchors.fill: parent
                anchors.margins: 11
                text: "⚠ " + (detailRoot.d.aur_notice || "")
                color: "#FEF3C7"
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
        }

        // Multi-Source Selector (Flatpak vs Arch/CachyOS vs AUR)
        RowLayout {
            visible: Boolean(detailRoot.d.available_sources && detailRoot.d.available_sources.length > 0)
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: "Origem de instalação:"
                color: "#C4B5FD"
                font.pixelSize: 12
                font.bold: true
            }

            Repeater {
                model: detailRoot.d.available_sources || []
                delegate: Button {
                    required property var modelData
                    readonly property bool active: detailRoot.effectiveSource === modelData.source
                    text: modelData.label + (modelData.installed ? " ✓" : "")
                    implicitHeight: 30
                    leftPadding: 12
                    rightPadding: 12
                    onClicked: {
                        detailRoot.selectedSource = modelData.source
                        detailRoot.selectedId = modelData.id
                    }
                    background: Rectangle {
                        radius: 8
                        color: parent.active ? "#8B5CF6" : (parent.hovered ? "#22163D" : "#160F28")
                        border.color: parent.active ? "#C084FC" : "#34245C"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: parent.active ? "#FFFFFF" : "#D4C8EE"
                        font.pixelSize: 11
                        font.bold: parent.active
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }
            Item { Layout.fillWidth: true }
        }

        // Metadata Specs Strip
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: specsRow.implicitHeight + 24

            Flow {
                id: specsRow
                anchors.fill: parent
                anchors.margins: 12
                spacing: 22

                ColumnLayout {
                    spacing: 2
                    Text { text: "Versão"; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                    Text { text: detailRoot.d.version || "—"; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                }
                ColumnLayout {
                    spacing: 2
                    Text { text: "Licença"; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                    Text { text: detailRoot.d.license || "—"; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                }
                ColumnLayout {
                    spacing: 2
                    Text { text: "Download"; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                    Text { text: detailRoot.d.download_size || "—"; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                }
                ColumnLayout {
                    spacing: 2
                    Text { text: "Instalado"; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                    Text { text: detailRoot.d.installed_size || "—"; color: "#F5F0FF"; font.pixelSize: 12; font.bold: true }
                }
                ColumnLayout {
                    visible: Boolean(detailRoot.d.permissions_summary)
                    spacing: 2
                    Text { text: "Permissões Flatpak"; color: "#9B8AC4"; font.pixelSize: 10; font.bold: true }
                    Text { text: detailRoot.d.permissions_summary || ""; color: "#C4B5FD"; font.pixelSize: 12; font.bold: true }
                }
            }
        }

        // Screenshot Gallery (with graceful offline placeholder)
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: (detailRoot.d.screenshots && detailRoot.d.screenshots.length > 0) ? 268 : 88

            ColumnLayout {
                anchors.fill: parent
                anchors.margins: 14
                spacing: 10

                Text {
                    text: "Capturas de Tela"
                    color: "#F5F0FF"
                    font.pixelSize: 15
                    font.bold: true
                }

                ListView {
                    visible: Boolean(detailRoot.d.screenshots && detailRoot.d.screenshots.length > 0)
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    orientation: ListView.Horizontal
                    spacing: 12
                    clip: true
                    model: detailRoot.d.screenshots || []

                    delegate: Rectangle {
                        required property string modelData
                        width: 340
                        height: 212
                        radius: 10
                        color: "#0E091A"
                        border.color: "#2E2052"
                        clip: true

                        Image {
                            anchors.fill: parent
                            anchors.margins: 4
                            source: modelData
                            asynchronous: true
                            cache: true
                            mipmap: true
                            fillMode: Image.PreserveAspectFit
                        }
                    }
                }

                Text {
                    visible: !detailRoot.d.screenshots || detailRoot.d.screenshots.length === 0
                    text: "Nenhuma captura de tela em cache no momento (conecte-se à internet para visualizar)."
                    color: "#8D7DB8"
                    font.pixelSize: 12
                }
            }
        }

        // Full Clean Description
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: descCol.implicitHeight + 28

            ColumnLayout {
                id: descCol
                anchors.fill: parent
                anchors.margins: 14
                spacing: 8

                Text {
                    text: "Sobre o Aplicativo"
                    color: "#F5F0FF"
                    font.pixelSize: 15
                    font.bold: true
                }

                Text {
                    text: detailRoot.d.description || detailRoot.d.summary || "Sem descrição detalhada disponível."
                    color: "#D8CCF2"
                    font.pixelSize: 13
                    lineHeight: 1.35
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
        }

        // Real ODRS Community Reviews (read-only, up to 5)
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: revCol.implicitHeight + 28

            ColumnLayout {
                id: revCol
                anchors.fill: parent
                anchors.margins: 14
                spacing: 10

                RowLayout {
                    Layout.fillWidth: true
                    Text {
                        text: "Avaliações da Comunidade (ODRS)"
                        color: "#F5F0FF"
                        font.pixelSize: 15
                        font.bold: true
                        Layout.fillWidth: true
                    }
                    Text {
                        text: detailRoot.d.rating_label || "Sem avaliações"
                        color: "#FBBF24"
                        font.pixelSize: 12
                        font.bold: true
                    }
                }

                Repeater {
                    model: detailRoot.d.reviews || []
                    delegate: Rectangle {
                        required property var modelData
                        Layout.fillWidth: true
                        radius: 10
                        color: "#1A122E"
                        border.color: "#2F2054"
                        implicitHeight: revItemCol.implicitHeight + 20

                        ColumnLayout {
                            id: revItemCol
                            anchors.fill: parent
                            anchors.margins: 10
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 8
                                Text {
                                    text: detailRoot.starsGlyphs(modelData.stars)
                                    color: "#FBBF24"
                                    font.pixelSize: 12
                                    font.bold: true
                                }
                                Text {
                                    text: modelData.summary || "Avaliação"
                                    color: "#F5F0FF"
                                    font.pixelSize: 12
                                    font.bold: true
                                    elide: Text.ElideRight
                                    Layout.fillWidth: true
                                }
                                Text {
                                    text: (modelData.user_display || "Usuário") + " • " + detailRoot.formatDatePt(modelData.date_created)
                                    color: "#9B8AC4"
                                    font.pixelSize: 10
                                }
                            }

                            Text {
                                visible: Boolean(modelData.description)
                                text: modelData.description || ""
                                color: "#D4C8EE"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }
                        }
                    }
                }

                Text {
                    visible: !detailRoot.d.reviews || detailRoot.d.reviews.length === 0
                    text: "Sem avaliações registradas no ODRS para este aplicativo (ou modo offline)."
                    color: "#8D7DB8"
                    font.pixelSize: 12
                }
            }
        }

        Item { implicitHeight: 16 }
    }
}
