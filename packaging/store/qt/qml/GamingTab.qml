import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// ProtonUp-Qt / ProtonPlus inspired Gaming & Proton Hub restyled in Big Sur Purple
ScrollView {
    id: root

    required property var storeBridge
    property string selectedLauncher: "steam"

    clip: true
    contentWidth: availableWidth

    function formatSizeMb(bytes) {
        if (!bytes || bytes <= 0) return ""
        return (bytes / 1048576.0).toFixed(0) + " MB"
    }

    function currentLauncherObj() {
        var list = storeBridge.launchers || []
        for (var i = 0; i < list.length; i++) {
            if (list[i].kind === selectedLauncher) return list[i]
        }
        return list.length > 0 ? list[0] : null
    }

    ColumnLayout {
        width: root.availableWidth - 28
        x: 14
        y: 14
        spacing: 16

        // Header + Refresh
        RowLayout {
            Layout.fillWidth: true
            spacing: 12

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Text {
                    text: "Gaming, Proton-GE, Proton-CachyOS & Wine"
                    color: "#F5F0FF"
                    font.pixelSize: 20
                    font.bold: true
                }
                Text {
                    text: storeBridge.gamingNotice
                    color: "#B9A8DC"
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }

            Button {
                text: storeBridge.gamingLoading ? "Atualizando..." : "Atualizar Releases"
                enabled: !storeBridge.gamingLoading && !storeBridge.busy
                implicitHeight: 34
                leftPadding: 14
                rightPadding: 14
                onClicked: storeBridge.loadGamingStatus(true)
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#A855F7" : "#8B5CF6"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#FFFFFF"
                    font.pixelSize: 12
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }
        }

        // System Gaming Stack Readiness Pills
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: stackFlow.implicitHeight + 24

            Flow {
                id: stackFlow
                anchors.fill: parent
                anchors.margins: 12
                spacing: 8

                Repeater {
                    model: [
                        { label: "Vulkan ICD", ok: !!storeBridge.gamingStack.vulkan_ready },
                        { label: "Proton-CachyOS SLR", ok: !!storeBridge.gamingStack.proton_cachyos_slr_installed },
                        { label: "Wine-CachyOS", ok: !!storeBridge.gamingStack.wine_ready },
                        { label: "umu-launcher", ok: !!storeBridge.gamingStack.umu_ready },
                        { label: "GameMode", ok: !!storeBridge.gamingStack.gamemode_ready },
                        { label: "MangoHud", ok: !!storeBridge.gamingStack.mangohud_ready },
                        { label: "Gamescope", ok: !!storeBridge.gamingStack.gamescope_ready },
                        { label: "Winetricks", ok: !!storeBridge.gamingStack.winetricks_ready },
                        { label: "Protontricks", ok: !!storeBridge.gamingStack.protontricks_ready }
                    ]
                    delegate: Rectangle {
                        required property var modelData
                        radius: 8
                        color: modelData.ok ? "#12352C" : "#24193B"
                        border.color: modelData.ok ? "#34D399" : "#443269"
                        implicitWidth: pillTxt.implicitWidth + 18
                        implicitHeight: 26

                        Text {
                            id: pillTxt
                            anchors.centerIn: parent
                            text: (modelData.ok ? "✓ " : "○ ") + modelData.label
                            color: modelData.ok ? "#A7F3D0" : "#B9A8DC"
                            font.pixelSize: 11
                            font.bold: modelData.ok
                        }
                    }
                }
            }
        }

        // Launcher Target Selector (Steam / Heroic / Lutris / Bottles)
        RowLayout {
            Layout.fillWidth: true
            spacing: 8

            Text {
                text: "Launcher de destino:"
                color: "#D4C8EE"
                font.pixelSize: 13
                font.bold: true
            }

            Repeater {
                model: storeBridge.launchers
                delegate: Button {
                    required property var modelData
                    readonly property bool active: root.selectedLauncher === modelData.kind
                    text: modelData.label + (modelData.detected ? " ✓" : "")
                    implicitHeight: 30
                    leftPadding: 12
                    rightPadding: 12
                    onClicked: root.selectedLauncher = modelData.kind
                    background: Rectangle {
                        radius: 8
                        color: parent.active ? "#8B5CF6" : (parent.hovered ? "#231740" : "#160F28")
                        border.color: parent.active ? "#C084FC" : "#34245C"
                    }
                    contentItem: Text {
                        text: parent.text
                        color: parent.active ? "#FFFFFF" : "#D4C8EE"
                        font.pixelSize: 12
                        font.bold: parent.active
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }
            Item { Layout.fillWidth: true }
        }

        // Installed Runners for Selected Launcher
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: installedCol.implicitHeight + 24

            ColumnLayout {
                id: installedCol
                anchors.fill: parent
                anchors.margins: 14
                spacing: 8

                Text {
                    readonly property var tgt: root.currentLauncherObj()
                    text: tgt
                        ? ("Runners instalados em " + tgt.label + " (" + tgt.install_dir + ")")
                        : "Runners instalados"
                    color: "#F5F0FF"
                    font.pixelSize: 14
                    font.bold: true
                }

                Repeater {
                    model: {
                        var tgt = root.currentLauncherObj()
                        return tgt ? tgt.installed_runners : []
                    }
                    delegate: Rectangle {
                        required property var modelData
                        Layout.fillWidth: true
                        radius: 10
                        color: "#1A122E"
                        border.color: "#302154"
                        implicitHeight: 44

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 12
                            anchors.rightMargin: 12
                            spacing: 10

                            Text {
                                text: modelData.name
                                color: "#F5F0FF"
                                font.pixelSize: 13
                                font.bold: true
                                Layout.fillWidth: true
                            }

                            Rectangle {
                                radius: 6
                                color: modelData.removable ? "#2E1C59" : "#163B38"
                                implicitWidth: tagT.implicitWidth + 12
                                implicitHeight: 22
                                Text {
                                    id: tagT
                                    anchors.centerIn: parent
                                    text: modelData.removable ? "Usuário" : "Sistema (CachyOS)"
                                    color: modelData.removable ? "#DDD6FE" : "#99F6E4"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }

                            Button {
                                visible: !!modelData.removable
                                text: "Remover"
                                enabled: !storeBridge.busy
                                implicitHeight: 28
                                leftPadding: 10
                                rightPadding: 10
                                onClicked: storeBridge.removeRunner(root.selectedLauncher, modelData.name)
                                background: Rectangle {
                                    radius: 7
                                    color: parent.hovered ? "#5B1E31" : "#3A1523"
                                }
                                contentItem: Text {
                                    text: parent.text
                                    color: "#FECDD3"
                                    font.pixelSize: 11
                                    font.bold: true
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                            }
                        }
                    }
                }

                Text {
                    visible: {
                        var tgt = root.currentLauncherObj()
                        return !tgt || !tgt.installed_runners || tgt.installed_runners.length === 0
                    }
                    text: "Nenhum runner customizado encontrado neste launcher ainda. Instale GE-Proton ou Proton-CachyOS abaixo em 1 clique."
                    color: "#9B8AC4"
                    font.pixelSize: 12
                    wrapMode: Text.WordWrap
                    Layout.fillWidth: true
                }
            }
        }

        // Upstream Releases: GE-Proton + Proton-CachyOS (SHA-512 verified)
        GridLayout {
            Layout.fillWidth: true
            columns: width >= 760 ? 2 : 1
            columnSpacing: 14
            rowSpacing: 14

            // GE-Proton Column
            Rectangle {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                radius: 14
                color: "#130D21"
                border.color: "#2A1E47"
                implicitHeight: geCol.implicitHeight + 24

                ColumnLayout {
                    id: geCol
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 8

                    Text {
                        text: "GE-Proton (GloriousEggroll)"
                        color: "#F5F0FF"
                        font.pixelSize: 15
                        font.bold: true
                    }
                    Text {
                        text: "Ideal para jogos Windows recentes, codecs de cutscenes e correções rápidas."
                        color: "#A998CF"
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Repeater {
                        model: storeBridge.geProtonReleases
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            radius: 10
                            color: "#1A122E"
                            border.color: "#302154"
                            implicitHeight: 54

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 10

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        text: modelData.tag
                                        color: "#F5F0FF"
                                        font.pixelSize: 13
                                        font.bold: true
                                    }
                                    Text {
                                        text: root.formatSizeMb(modelData.size_bytes) + (modelData.checksum_url ? " • SHA-512" : "")
                                        color: "#9B8AC4"
                                        font.pixelSize: 11
                                    }
                                }

                                Button {
                                    text: "Instalar"
                                    enabled: !storeBridge.busy
                                    implicitHeight: 28
                                    leftPadding: 12
                                    rightPadding: 12
                                    onClicked: storeBridge.installRunner("ge-proton", modelData.tag, root.selectedLauncher)
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#FFFFFF"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        visible: !storeBridge.geProtonReleases || storeBridge.geProtonReleases.length === 0
                        text: "Conecte-se à internet e clique em 'Atualizar Releases' para listar GE-Proton."
                        color: "#9B8AC4"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }

            // Proton-CachyOS Column
            Rectangle {
                Layout.fillWidth: true
                Layout.alignment: Qt.AlignTop
                radius: 14
                color: "#130D21"
                border.color: "#2A1E47"
                implicitHeight: cachyCol.implicitHeight + 24

                ColumnLayout {
                    id: cachyCol
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 8

                    Text {
                        text: "Proton-CachyOS (SLR)"
                        color: "#F5F0FF"
                        font.pixelSize: 15
                        font.bold: true
                    }
                    Text {
                        text: "Otimizado para Wayland HDR, NTSYNC e patches de baixa latência CachyOS."
                        color: "#A998CF"
                        font.pixelSize: 11
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }

                    Repeater {
                        model: storeBridge.protonCachyosReleases
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            radius: 10
                            color: "#1A122E"
                            border.color: "#302154"
                            implicitHeight: 54

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 10

                                ColumnLayout {
                                    Layout.fillWidth: true
                                    spacing: 2
                                    Text {
                                        text: modelData.tag
                                        color: "#F5F0FF"
                                        font.pixelSize: 13
                                        font.bold: true
                                        elide: Text.ElideRight
                                        Layout.fillWidth: true
                                    }
                                    Text {
                                        text: root.formatSizeMb(modelData.size_bytes) + (modelData.checksum_url ? " • SHA-512" : "")
                                        color: "#9B8AC4"
                                        font.pixelSize: 11
                                    }
                                }

                                Button {
                                    text: "Instalar"
                                    enabled: !storeBridge.busy
                                    implicitHeight: 28
                                    leftPadding: 12
                                    rightPadding: 12
                                    onClicked: storeBridge.installRunner("proton-cachyos", modelData.tag, root.selectedLauncher)
                                    background: Rectangle {
                                        radius: 8
                                        color: parent.hovered ? "#A855F7" : "#8B5CF6"
                                    }
                                    contentItem: Text {
                                        text: parent.text
                                        color: "#FFFFFF"
                                        font.pixelSize: 11
                                        font.bold: true
                                        horizontalAlignment: Text.AlignHCenter
                                        verticalAlignment: Text.AlignVCenter
                                    }
                                }
                            }
                        }
                    }

                    Text {
                        visible: !storeBridge.protonCachyosReleases || storeBridge.protonCachyosReleases.length === 0
                        text: "Conecte-se à internet e clique em 'Atualizar Releases' para listar Proton-CachyOS."
                        color: "#9B8AC4"
                        font.pixelSize: 12
                        wrapMode: Text.WordWrap
                        Layout.fillWidth: true
                    }
                }
            }
        }

        Item { implicitHeight: 12 }
    }
}
