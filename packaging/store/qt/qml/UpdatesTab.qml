import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

// Topgrade-inspired 4-Layer Unified Update Hub (Flatpak, Gaming Runners, Media/Gaming, Base/Kernel)
ScrollView {
    id: root

    required property var storeBridge

    clip: true
    contentWidth: availableWidth

    ColumnLayout {
        width: root.availableWidth - 28
        x: 14
        y: 14
        spacing: 16

        // Header + Check & Update All
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            ColumnLayout {
                Layout.fillWidth: true
                spacing: 3
                Text {
                    text: "Central Unificada de Atualizações"
                    color: "#F5F0FF"
                    font.pixelSize: 20
                    font.bold: true
                }
                Text {
                    text: storeBridge.totalUpdates > 0
                        ? (storeBridge.totalUpdates + " atualização(ões) encontrada(s) • " + storeBridge.actionableUpdates + " aplicável(is) agora")
                        : "Tudo em dia nas 4 camadas monitoradas."
                    color: "#B9A8DC"
                    font.pixelSize: 12
                }
            }

            Button {
                text: "Abrir Update Center"
                implicitHeight: 34
                leftPadding: 14
                rightPadding: 14
                onClicked: storeBridge.openUpdateCenter()
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#2B1E4D" : "#1E1438"
                    border.color: "#4B357D"
                }
                contentItem: Text {
                    text: parent.text
                    color: "#E9D5FF"
                    font.pixelSize: 12
                    font.bold: true
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
            }

            Button {
                text: storeBridge.updatesLoading ? "Verificando..." : "Verificar"
                enabled: !storeBridge.updatesLoading && !storeBridge.busy
                implicitHeight: 34
                leftPadding: 14
                rightPadding: 14
                onClicked: storeBridge.loadUpdates(true)
                background: Rectangle {
                    radius: 9
                    color: parent.hovered ? "#2B1E4D" : "#1E1438"
                    border.color: "#4B357D"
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
                text: "Atualizar Tudo"
                enabled: !storeBridge.busy && !storeBridge.updatesLoading
                implicitHeight: 34
                leftPadding: 16
                rightPadding: 16
                onClicked: storeBridge.applyUpdates("all")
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

        // Live ISO vs Btrfs Snapper Environment Banner
        Rectangle {
            Layout.fillWidth: true
            radius: 12
            color: storeBridge.isLiveIso ? "#23173B" : "#122926"
            border.color: storeBridge.isLiveIso ? "#8B5CF6" : "#34D399"
            implicitHeight: noticeText.implicitHeight + 22

            Text {
                id: noticeText
                anchors.fill: parent
                anchors.margins: 11
                text: storeBridge.updateNotice
                color: storeBridge.isLiveIso ? "#E9D5FF" : "#A7F3D0"
                font.pixelSize: 12
                wrapMode: Text.WordWrap
            }
        }

        // 4 Layered Cards
        Repeater {
            model: storeBridge.updateLayers
            delegate: Rectangle {
                id: layerCard
                required property var modelData
                Layout.fillWidth: true
                radius: 14
                color: "#130D21"
                border.color: "#2A1E47"
                implicitHeight: layerCol.implicitHeight + 24

                ColumnLayout {
                    id: layerCol
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 10

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10

                        ColumnLayout {
                            Layout.fillWidth: true
                            spacing: 2
                            Text {
                                text: layerCard.modelData.title
                                color: "#F5F0FF"
                                font.pixelSize: 15
                                font.bold: true
                            }
                            Text {
                                text: layerCard.modelData.subtitle
                                color: "#A998CF"
                                font.pixelSize: 12
                                wrapMode: Text.WordWrap
                                Layout.fillWidth: true
                            }
                        }

                        Rectangle {
                            radius: 8
                            color: (layerCard.modelData.items && layerCard.modelData.items.length > 0) ? "#3B226E" : "#1A132B"
                            implicitWidth: cntLabel.implicitWidth + 14
                            implicitHeight: 24
                            Text {
                                id: cntLabel
                                anchors.centerIn: parent
                                text: (layerCard.modelData.items ? layerCard.modelData.items.length : 0) + " pendente(s)"
                                color: "#E9D5FF"
                                font.pixelSize: 11
                                font.bold: true
                            }
                        }

                        Button {
                            text: "Atualizar Camada"
                            enabled: !storeBridge.busy && !!layerCard.modelData.can_apply_now && Boolean(layerCard.modelData.items && layerCard.modelData.items.length > 0)
                            implicitHeight: 30
                            leftPadding: 12
                            rightPadding: 12
                            onClicked: storeBridge.applyUpdates(layerCard.modelData.slug)
                            background: Rectangle {
                                radius: 8
                                color: parent.enabled ? (parent.hovered ? "#A855F7" : "#8B5CF6") : "#201736"
                            }
                            contentItem: Text {
                                text: parent.text
                                color: parent.enabled ? "#FFFFFF" : "#6F5F94"
                                font.pixelSize: 11
                                font.bold: true
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }
                        }
                    }

                    Repeater {
                        model: layerCard.modelData.items || []
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            radius: 9
                            color: "#1B1330"
                            border.color: modelData.critical ? "#A855F7" : "#2D204C"
                            implicitHeight: 42

                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                anchors.rightMargin: 12
                                spacing: 10

                                Text {
                                    text: modelData.name
                                    color: "#F5F0FF"
                                    font.pixelSize: 12
                                    font.bold: true
                                }
                                Text {
                                    text: modelData.current_version + " → " + modelData.target_version
                                    color: "#C4B5FD"
                                    font.pixelSize: 11
                                    Layout.fillWidth: true
                                    elide: Text.ElideRight
                                }
                                Text {
                                    text: modelData.source_badge
                                    color: "#9B8AC4"
                                    font.pixelSize: 10
                                    font.bold: true
                                }
                            }
                        }
                    }
                }
            }
        }

        // Execution History Card
        Rectangle {
            Layout.fillWidth: true
            radius: 14
            color: "#130D21"
            border.color: "#2A1E47"
            implicitHeight: histCol.implicitHeight + 24

            ColumnLayout {
                id: histCol
                anchors.fill: parent
                anchors.margins: 14
                spacing: 8

                Text {
                    text: "Histórico Recente"
                    color: "#F5F0FF"
                    font.pixelSize: 14
                    font.bold: true
                }

                Repeater {
                    model: storeBridge.updateHistory
                    delegate: RowLayout {
                        required property var modelData
                        Layout.fillWidth: true
                        spacing: 10

                        Text {
                            text: modelData.status === "ok" ? "✓" : "•"
                            color: modelData.status === "ok" ? "#34D399" : "#FBBF24"
                            font.bold: true
                        }
                        Text {
                            text: modelData.action + " — " + modelData.summary
                            color: "#D4C8EE"
                            font.pixelSize: 11
                            elide: Text.ElideRight
                            Layout.fillWidth: true
                        }
                    }
                }

                Text {
                    visible: !storeBridge.updateHistory || storeBridge.updateHistory.length === 0
                    text: "Nenhuma instalação ou atualização registrada nesta sessão."
                    color: "#9B8AC4"
                    font.pixelSize: 12
                }
            }
        }

        Item { implicitHeight: 12 }
    }
}
