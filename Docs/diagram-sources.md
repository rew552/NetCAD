# 作例と部品集の読み方

実在製品の仕様を参照して描いた架空の構成です。名前、アドレス、番号は作例用です。実機への設定投入や機器間の互換性判定は行いません。配置・変更方法は[部品と構成テンプレート](parts.md)を参照してください。

## 仮想基盤

- 標準スイッチではポートグループがホスト内にあり、業務 VM の vNIC と管理用 vmk0 の所属を区別します。vDS ではホスト上のプロキシスイッチが転送を担い、分散ポートグループを複数ホストで共有します。参加の破線は管理上の関係です。vCenter をデータ経路には置きません。物理 NIC の対応はホスト別に扱います。[Broadcom の vDS オブジェクトとホスト参加手順](https://developer.broadcom.com/xapis/vsphere-web-services-api/latest/vim.DistributedVirtualSwitch.html)を参照しました。
- Hyper-V の外部は物理接続を持ち、内部はホストと VM、プライベートは VM 同士に範囲を限定しています。外部の管理 OS 共有と Switch Embedded Teaming は個別の選択肢です。[Microsoft の仮想スイッチ種別](https://learn.microsoft.com/ja-jp/windows-server/virtualization/hyper-v/plan/plan-hyper-v-networking-in-windows-server)と [New-VMSwitch のパラメーター](https://learn.microsoft.com/en-us/powershell/module/hyper-v/new-vmswitch?view=windowsserver2025-ps)を参照しました。

## ONTAP

- [ネットワーク構成要素](https://docs.netapp.com/us-en/ontap/networking/networking_components_of_a_cluster_overview.html)と [LIF の移行](https://docs.netapp.com/us-en/ontap/networking/migrate_a_lif.html)を基に、同一ブロードキャストドメインで NAS LIF を移行した後の状態を描いています。SVM への所属、ホーム、現在のノードとポートは独立しています。VLAN ポートから ifgrp と物理ポートをたどれます。
- [NFS のジャンクションパス](https://docs.netapp.com/us-en/ontap/nfs-config/ontap-nfs-exports-concept.html)と [SMB 共有のパス](https://docs.netapp.com/us-en/ontap/smb-config/requirements-create-share-concept.html)は SVM の名前空間での位置を示します。クライアントのマウント先・ドライブ名、ボリューム名とは個別に指定します。
- [igroup と LUN の関係](https://docs.netapp.com/us-en/ontap/san-admin/igroups-concept.html)では iSCSI の IQN または FC の WWPN によりアクセス先が決まります。作例の LUN ID 0 は別々の igroup への割当です。利用関係の説明に絞り、ゾーニングや複数経路は省略しています。
- [FAS8700 の設置資料 3 ページ](https://docs.netapp.com/p/ontap-systems/fas/Installation-And-Setup-Instructions-fas8700.pdf#page=3)と [IOM12 の SAS 配線規則](https://docs.netapp.com/us-en/ontap-systems/sas3/install-cabling-rules.html)に沿った、DS224C 3 段、1 スタックのマルチパス HA 例です。A の 0a は先頭棚の IOM A 1 番、B の 0a は IOM B 1 番へ。A の 0d は末尾棚の IOM B 3 番、B の 0d は IOM A 3 番へ。棚間は同じ系統の 3 番から次段の 1 番へつなぎます。速度は 1 レーン当たりで、管理、HA、クラスター、電源の配線は省略しています。
