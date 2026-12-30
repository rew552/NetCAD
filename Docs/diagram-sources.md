# 作例と部品集の読み方

実在製品の仕様を参照して描いた架空の構成です。名前、アドレス、番号は作例用です。実機への設定投入や機器間の互換性判定は行いません。配置・変更方法は[部品と構成テンプレート](parts.md)を参照してください。

## VLAN とアドレスの書き分け

- [日経BOOKプラスの作図例](https://bookplus.nikkei.com/atcl/column/011300641/031300010/)を参考に、複数の機器が共有するセグメントを太い横線、個別の機器からの接続を細い枝線で区別します。
- [Packet Pushers の L3 構成図](https://packetpushers.net/blog/how-to-draw-clear-l3-logical-network-diagrams/)では、一つのサブネットに複数の機器がつながり、機器側には短い IP が並びます。[端点の表記例](https://packetpushers.net/blog/network-documentation-series-logical-diagram/)も参考に、VLAN ID と CIDR はセグメントに一度だけ記載し、機器側に必要な IP や IF 名を添えます。用途名を凡例にまとめるのは NetCAD での選択です。

## トランクと論理インターフェース

- [Cisco のキャンパス構成図 57](https://www.cisco.com/c/dam/en/us/td/docs/solutions/Enterprise/Campus/HA_campus_DG/hacampus-dg.pdf#page=63)では「Layer 2 Trunk」、[Juniper の図 5](https://www.juniper.net/documentation/us/en/software/junos/stp-l2/stp-l2.pdf#page=180)では「Trunk」と記しています。[Cisco の設定手順](https://www.cisco.com/c/dam/en/us/td/docs/solutions/CVD/Oct2015/CVD-Campus_LAN_L2_Access_Simplified_Dist_Deployment-Oct2015.pdf#page=31)では、許可 VLAN と Native VLAN を別に指定します。NetCAD は接続を追う図と、許可リストを調べる一覧を分けました。作図上の選択であり、統一規格ではありません。
- [同じキャンパス設計ガイドの図 22](https://www.cisco.com/c/dam/en/us/td/docs/solutions/Enterprise/Campus/HA_campus_DG/hacampus-dg.pdf#page=33)は複数 VLAN が通る区間を色分けしています。[NSRC の教材 32 ページ](https://nsrc.org/workshops/2011/nsrc-interlab-wunca/raw-attachment/wiki/Agenda/02_Layer2_Network_Design.pdf#page=32)では共用リンク上のタグ付きフレームを色で識別できます。NetCAD の[論理図](media/trunk-frame.png)では、VLAN ごとに線を引き、共通する部分に必要な大きさの囲みを描けます。1 本の物理配線の本数と混同しないよう、LAG は別の操作にしています。
- [Cisco のブリッジ構成図 1](https://www.cisco.com/c/en/us/td/docs/routers/sdwan/configuration/bridging/ios-xe-17/bridging-book-xe/m-bridging-xe-sd-wan.pdf#page=2)では 1 つの VRF と複数の SVI、対応する VLAN、物理ポートの関係を層に分けています。[VRF-Lite の図 8](https://www.cisco.com/c/dam/en/us/td/docs/solutions/Enterprise/Campus/Network_Virtualization/sccsol-over.pdf#page=18)では領域を色で区別しています。NetCAD ではグループ名と枠でも所属が分かるようにします。

## 仮想基盤

- 標準スイッチではポートグループがホスト内にあり、業務 VM の vNIC と管理用 vmk0 の所属を区別します。vDS ではホスト上のプロキシスイッチが転送を担い、分散ポートグループを複数ホストで共有します。参加の破線は管理上の関係です。vCenter をデータ経路には置きません。物理 NIC の対応はホスト別に扱います。[Broadcom の vDS オブジェクトとホスト参加手順](https://developer.broadcom.com/xapis/vsphere-web-services-api/latest/vim.DistributedVirtualSwitch.html)を参照しました。
- Hyper-V の外部は物理接続を持ち、内部はホストと VM、プライベートは VM 同士に範囲を限定しています。外部の管理 OS 共有と Switch Embedded Teaming は個別の選択肢です。[Microsoft の仮想スイッチ種別](https://learn.microsoft.com/ja-jp/windows-server/virtualization/hyper-v/plan/plan-hyper-v-networking-in-windows-server)と [New-VMSwitch のパラメーター](https://learn.microsoft.com/en-us/powershell/module/hyper-v/new-vmswitch?view=windowsserver2025-ps)を参照しました。

## ONTAP

- [ネットワーク構成要素](https://docs.netapp.com/us-en/ontap/networking/networking_components_of_a_cluster_overview.html)と [LIF の移行](https://docs.netapp.com/us-en/ontap/networking/migrate_a_lif.html)を基に、同一ブロードキャストドメインで NAS LIF を移行した後の状態を描いています。SVM への所属、ホーム、現在のノードとポートは独立しています。VLAN ポートから ifgrp と物理ポートをたどれます。
- [NFS のジャンクションパス](https://docs.netapp.com/us-en/ontap/nfs-config/ontap-nfs-exports-concept.html)と [SMB 共有のパス](https://docs.netapp.com/us-en/ontap/smb-config/requirements-create-share-concept.html)は SVM の名前空間での位置を示します。クライアントのマウント先・ドライブ名、ボリューム名とは個別に指定します。
- [igroup と LUN の関係](https://docs.netapp.com/us-en/ontap/san-admin/igroups-concept.html)では iSCSI の IQN または FC の WWPN によりアクセス先が決まります。作例の LUN ID 0 は別々の igroup への割当です。利用関係の説明に絞り、ゾーニングや複数経路は省略しています。
- [FAS8700 の設置資料 3 ページ](https://docs.netapp.com/p/ontap-systems/fas/Installation-And-Setup-Instructions-fas8700.pdf#page=3)と [IOM12 の SAS 配線規則](https://docs.netapp.com/us-en/ontap-systems/sas3/install-cabling-rules.html)に沿った、DS224C 3 段、1 スタックのマルチパス HA 例です。A の 0a は先頭棚の IOM A 1 番、B の 0a は IOM B 1 番へ。A の 0d は末尾棚の IOM B 3 番、B の 0d は IOM A 3 番へ。棚間は同じ系統の 3 番から次段の 1 番へつなぎます。速度は 1 レーン当たりで、管理、HA、クラスター、電源の配線は省略しています。

## 図種別の見本

[ネットワーク図の描き分け](https://www.n-study.com/internetworking-overview/network-diagram/)と [Microsoft の Web アーキテクチャ例](https://learn.microsoft.com/en-us/azure/architecture/web-apps/app-service/architectures/basic-web-app)を参照し、[業務システムの作例](parts.md#同じ業務システムを-3-種類の図で見る)では処理の順、ケーブル、経路を別々に示しました。概要は片方向の要求、物理はホストから ToR まで、論理は 1 台のホストと外部セグメントを抜粋しています。管理 VLAN と業務 VLAN の間の通信許可は表していません。

- 「スイッチスタック」は [Cisco StackWise のリング例](https://www.cisco.com/c/en/us/products/collateral/switches/catalyst-9300-series-switches/white-paper-c11-741468.html)を参考に、各メンバーの専用ポート S1 と他方の S2 を結びました。前面のデータポートは一部のみです。
- 「SAN 二重化」は [2 つの FC ファブリックの構成例](https://docs.netapp.com/us-en/ontap/san-config/fc-fcoe-recommended-zoning-configuration.html)を参考に、A と B を独立させています。筐体とコントローラーの配線を示し、LUN 利用は「SAN の LUN 利用」で確認できます。実機のポート互換性、ゾーニング、マルチパスの設定は扱いません。
- 「電源 A・B 二系統」では [Dell の PDU 配置例](https://i.dell.com/sites/content/shared-content/data-sheets/en/Documents/del-pdu-buyers-guide.pdf#page=6)を参考に、別々の PSU を異なる PDU と UPS に接続しました。電源容量や上流の電気設備は省略しています。
- 「冗長ネットワーク」は上流の二重化と同期接続、「冗長ファイアウォール」は専用線で制御と状態同期を分ける場合の抜粋です。どちらも製品ごとの HA 要件や通信可能性の判定は行いません。

## 接続と基本図形の参考資料

- draw.io の[折れ点と線分の調整](https://www.drawio.com/docs/manual/connectors/waypoints-connectors/)と[線同士の接続](https://www.drawio.com/docs/manual/connectors/connectors-join/)を参考にしました。NetCAD では配線中のドラッグで経路を動かし、線上のクリックで接続する操作にまとめました。
- Excel の[図形の種類と位置・寸法](https://learn.microsoft.com/en-us/office/vba/api/excel.shapes.addshape)、[Office の図形の分類](https://learn.microsoft.com/en-us/office/vba/api/office.msoautoshapetype)、[DrawingML の図形名](https://learn.microsoft.com/en-us/dotnet/api/documentformat.openxml.drawing.shapetypevalues?view=openxml-3.0.1)を参照しました。画面と SVG・PNG には [NetCAD の輪郭](../src/autoshape/catalog.rs)を使い、XLSX では対応する図形名を指定します。

## 機器とラフ図の記号

- [Cisco のネットワーク記号](https://www.cisco.com/c/en/us/about/brand-center/network-topology-icons.html)と [draw.io のネットワーク図](https://www.drawio.com/docs/diagram-types/network-diagrams/)を参照しました。ルーターは四方向の矢印、スイッチは双方向の転送、ファイアウォールはれんが壁を手掛かりにしています。
- [NetApp の ESXi ネットワーク図](https://docs.netapp.com/us-en/ontap-select-9171/concept_nw_vsphere_vswitch_config.html)と [Microsoft の仮想スイッチの説明](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/virtual-switch)を参照しました。物理スイッチにはポート列、仮想スイッチには V を添えました。ラフの記号で実際のポート数や外部への接続は指定しません。
- [NetApp のストレージ階層と ESXi の図](https://docs.netapp.com/us-en/ontap-select-9101/concept_stor_concepts_chars.html)を参考に、装置、棚、論理的な利用先を区別しました。V、VM、DS、LUN を添える表記は NetCAD 独自のものです。[当初の 36 種類](media/rough-icons-36.png)はすべて独自に作成し、ベンダーの図版は収録していません。
- [Intel の 4 ポート NIC](https://www.intel.com/content/www/us/en/products/sku/184824/intel-ethernet-network-adapter-i350t4-for-ocp-3-0/specifications.html)、[NTT 東日本の回線終端装置の説明](https://flets.com/navigation/column/optical-line-not-connected/)、[Cisco の IP 電話の接続図](https://www.cisco.com/c/en/us/td/docs/voice_ip_comm/cuipph/MPP/8800/english/adminguide/p881_b_8800-mpp-ag.pdf#page=44)を参考に、配線で区別する端点を独立させました。IP 電話はスイッチと PC を接続できる機種の例です。
- [Microsoft の負荷分散構成](https://learn.microsoft.com/ja-jp/azure/load-balancer/components)にあるフロントエンドとバックエンド、[Cisco の VRF とインターフェース](https://www.cisco.com/c/en/us/td/docs/switches/lan/catalyst9600/software/release/17-15/configuration_guide/rtng/b_1715_rtng_9600_cg/configuring_vrf_lite.pdf#page=15)、[Meraki の SSID と VLAN](https://documentation.meraki.com/Wireless/Design_and_Configure/Configuration_Guides/Client_Addressing_and_Bridging/VLAN_Tagging)を参考に、編集できる論理部品を用意しました。初期値の VLAN 20 は一例です。

## 標準アイコンで描く4つの構成

旧版の 25 種で描いた図と、同じ位置・名前・接続を保って記号を置き換えた図を並べました。図の文字を隠したときに、同じ絵で別の役割を表してしまう箇所を調べました。下の作例は接続や役割を説明するための略図です。製品名、冗長化の詳細や設定値は省きました。

| 用途と参照資料 | 25 種で描いたときの問題 | 採用した図柄と残した図柄 |
|---|---|---|
| 社内 LAN と無線認証　[Cisco の 802.1X 構成図（2 ページ）](https://www.cisco.com/c/en/us/support/docs/wireless-mobility/wireless-lan-wlan/201044-802-1x-authentication-with-PEAP-ISE-2-1.pdf#page=2) | [変更前](media/rough-before-1.png)　AP と制御用の WLC が両方ともアンテナになり、認証先は一般のサーバーと同じでした。 | [作例](media/rough-1.png)　AP の電波とコントローラーの分岐を区別し、認証を盾で示しました。端末とスイッチはそのままです。 |
| 拠点間接続　[Microsoft の ExpressRoute とサイト間 VPN](https://learn.microsoft.com/en-us/azure/architecture/reference-architectures/hybrid-networking/expressroute) | [変更前](media/rough-before-2.png)　主回線、予備回線と接続先がすべて雲で、ルーターと VPN の終端も同じ絵でした。 | [作例](media/rough-2.png)　ビルで拠点を示し、閉域網、インターネット、VPN ゲートウェイを追加しました。上段は閉域経路、下段は VPN の予備経路です。雲は接続先に使います。 |
| Web 公開　[Microsoft の Traffic Manager と Application Gateway](https://learn.microsoft.com/en-us/azure/architecture/high-availability/traffic-manager-application-gateway) | [変更前](media/rough-before-3.png)　DNS とリバースプロキシを同じサーバーで表したため、名前解決と Web 要求の経路を読み分けにくい状態でした。 | [作例](media/rough-3.png)　1 リージョンに絞り、DNS をブラウザーの下に分け、入口をプロキシで表しました。FW、負荷分散、Web VM と DB は既存の記号です。 |
| データセンターとクラウド　[Microsoft の DPM・MABS によるバックアップ](https://learn.microsoft.com/en-us/azure/backup/backup-architecture) | [変更前](media/rough-before-4.png)　ラック 1 台を施設の代わりに使い、バックアップと監視はどちらもサーバーでした。 | [作例](media/rough-4.png)　データセンターとバックアップを独立させ、資料で説明される保管先の監視を波形で添えました。ホスト、VM、ローカルのストレージとクラウドは既存の記号です。 |

**最初の 4 例で別名を選んだ理由**　「DHCP」「アドレス配布」「Web サーバー」「公開サービス」からサーバーを選べます。今回の 4 例にアドレス配布専用の経路はなく、公開先も VM やサーバーで表せるため、当初は専用の絵を増やしませんでした。クラウドや Windows Server も扱う今回の拡充では、DHCP と Web アプリの図柄を追加しました。旧来の別名は保持しています。

**見送ったもの**　ベンダーごとのゲートウェイや WAF のロゴは使わず、今回の図で必要な中継や防御の役割をプロキシと FW に分けました。参照した図版や素材は同梱していません。追加した 11 種も [NetCAD の描画コード](../src/render/icons.rs)で独自に作図しました。

## クラウドと仮想化のアイコン

従来の 36 種では、インターネット側の配信と内部の負荷分散、仮想ネットワークとサブネット、ファイルとオブジェクトの保管を描き分けにくい場面がありました。[draw.io の AWS ライブラリ](https://www.drawio.com/docs/diagram-types/aws-diagrams/)のように作図対象から候補を絞れるよう、NetCAD では「アイコン集」を切り替えます。標準では役割を、製品別ではその役割を担うサービスを選べます。

| 作例と参照資料 | 以前の代用と今回の描き分け |
|---|---|
| [AWS の Web 配信](media/rough-5.png)　[CloudFront の配信元](https://docs.aws.amazon.com/AmazonCloudFront/latest/DeveloperGuide/DownloadDistS3AndCustomOrigins.html) | 配信と中継をプロキシの絵で兼用せず、CDN と L7 負荷分散を区別しました。DNS の問い合わせ、静的ファイルの S3、アプリケーションの ALB を別の枝にしました。 |
| [Azure のハブとスポーク](media/rough-6.png)　[ハブとスポーク](https://learn.microsoft.com/en-us/azure/architecture/networking/architecture/hub-spoke)・[プライベートエンドポイント](https://learn.microsoft.com/en-us/azure/private-link/private-endpoint-overview) | クラウドの雲を 1 個置くだけでは区別できない VNet、ピアリング、サービスの接続先を示しました。ハブとスポークは同じ VNet の図柄で、名前を変えています。 |
| [Google Cloud の VPC 接続](media/rough-7.png)　[Cloud Run とプライベートネットワーク](https://docs.cloud.google.com/run/docs/securing/private-networking) | VM とコンテナ実行環境を分け、VPC から接続する計算資源とキャッシュも区別しました。外部の負荷分散にはAWS でも使う L7 の図柄を共用します。 |
| [Oracle Cloud の閉域接続](media/rough-8.png)　[OCI ネットワークの構成要素](https://docs.oracle.com/en-us/iaas/Content/Network/Concepts/overview.htm) | 閉域網と雲でまとめていた範囲に、専用接続、中継ゲートウェイ、仮想ネットワークとサブネットを追加しました。物理回線の冗長化や経路表の設定は省いています。 |
| [VMware NSX の階層ルーティング](media/rough-9.png)　[NSX の論理経路](https://blogs.vmware.com/networkvirtualization/2018/02/nsx-t-multi-tiered-routing-architecture.html/) | Tier-1 に経路表の絵を使うと転送経路上の役割を誤読しやすいので、Tier-0 と同じ円と四方向の矢印にそろえました。中央の 0・1 と円の塗りで階層を区別します。管理系の機器は転送経路に含めていません。 |

**役割を区別するために見直した記号**

- [Cloud Router](https://docs.cloud.google.com/network-connectivity/docs/router/concepts/overview) は BGP と経路広告の矢印、[ルートテーブル](https://docs.aws.amazon.com/vpc/latest/userguide/VPC_Route_Tables.html)は行が並ぶ表で示します。[Traffic Manager](https://learn.microsoft.com/en-us/azure/traffic-manager/traffic-manager-how-it-works) は名前解決で行き先を選ぶため DNS を添え、[Global Accelerator](https://docs.aws.amazon.com/global-accelerator/latest/dg/what-is-global-accelerator.html) は地球から分かれる経路で示します。
- [負荷分散の比較](media/rough-load-balancers.png)では、[Azure Application Gateway](https://learn.microsoft.com/en-us/azure/application-gateway/tcp-tls-proxy-overview) と [OCI Load Balancer](https://docs.oracle.com/en-us/iaas/Content/Balance/Reference/lb-vs-nlb.htm) に L4/7、[OCI Network Load Balancer](https://docs.oracle.com/en-us/iaas/Content/NetworkLoadBalancer/introduction.htm) に L3/4 と記し、対応する層を示します。設定済みの通信方式は図柄だけでは決まりません。
- [Intune](https://learn.microsoft.com/en-us/mem/intune/fundamentals/what-is-intune) は管理画面と複数の端末、[IoT Hub](https://learn.microsoft.com/en-us/azure/iot-hub/about-iot-hub) は複数の端末と集約点で示します。端末やセンサー単体とは図柄も検索用の別名も分けました。
- [OneDrive](https://learn.microsoft.com/en-gb/office365/servicedescriptions/onedrive-for-business-service-description) はフォルダーの同期、[FabricPool](https://docs.netapp.com/us-en/ontap/fabricpool/tiering-policies-concept.html) はストレージ階層間の移動、[Storage Account](https://learn.microsoft.com/en-us/azure/storage/common/storage-account-overview) は異なる保管先をまとめる枠で示します。

**製品ファミリーと構成図上の役割**

- [Cisco の StackWise 解説](https://www.cisco.com/c/en/us/products/collateral/switches/catalyst-9300-series-switches/white-paper-c11-741468.html)に基づき、複数の Catalyst を 1 台の論理スイッチとして扱うスタックを 1 つの絵にしました。単体との違いは筐体の段数で示します。
- [Cisco の VXLAN 設計例](https://www.cisco.com/c/en/us/td/docs/dcn/whitepapers/cisco-vxlan-bgp-evpn-design-and-implementation-guide.pdf#page=5)を参考に、[Spine と Leaf の作例](media/rough-cisco.png)では両方に Nexus スイッチを使いました。機種の型番は各図で必要に応じて記入します。[ACI](https://www.cisco.com/c/en/us/solutions/data-center-virtualization/application-centric-infrastructure/aci-secure-adc-design-guide.html) の記号はファブリック全体を表します。
- NetApp は [ONTAP システムの製品群](https://docs.netapp.com/us-en/ontap-systems-family/intro-family.html)と [E-Series、EF-Series](https://docs.netapp.com/us-en/e-series-family/intro-family.html) を参考に、装置を選ぶ項目と、ONTAP の接続やデータ管理を示す項目を分けました。

**収録範囲**　名称と分類の確認には [AWS](https://aws.amazon.com/products/)、[Azure](https://azure.microsoft.com/en-us/products/)、[Google Cloud](https://cloud.google.com/products)、[Microsoft 365](https://www.microsoft.com/en-us/microsoft-365/products-apps-services)、[Hyper-V](https://learn.microsoft.com/en-us/windows-server/virtualization/hyper-v/overview)、[Cisco のキャンパス設計](https://www.cisco.com/c/en/us/td/docs/solutions/CVD/Campus/cisco-sda-design-guide.pdf#page=6)、[NetApp ONTAP](https://docs.netapp.com/us-en/ontap/concepts/index.html) も参照しました。製品の全型番、契約プランやバージョン違いは収録していません。図の線は説明用で、各製品の導入手順や設定の検証結果を表しません。

**図柄の出所**　[AWS の記号一覧](https://aws.amazon.com/architecture/icons/)、[Azure の記号一覧](https://learn.microsoft.com/en-us/azure/architecture/icons/)、[Google Cloud の記号一覧](https://cloud.google.com/icons?hl=en)は、対象とするサービスの検討に使いました。[第17章](17-nonfunctional.md)に従い、各社の配布ファイルやロゴは取り込んでいません。[NetCAD の描画処理](../src/render/icons.rs)で共通の図柄、[集ごとの枠](../src/render/icons/roles.rs)、[製品固有の図柄](../src/render/icons/products.rs)、[機器固有の外形](../src/render/icons/devices.rs)を描きます。初期色は NetCAD で選んだものです。

[作例の生成方法](development.md)・[アイコン集と検索用の別名](rough-icons.md)
