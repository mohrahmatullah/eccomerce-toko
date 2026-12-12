//! Izin admin per sub-peran (FRD §2.2, kolom admin). Satu-satunya tabel izin; handler memanggil `can`.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AdminRole {
    SuperAdmin,
    OpsAdmin,
    DisputeMediator,
    SupportViewer,
}

impl AdminRole {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "SUPER_ADMIN" => Some(Self::SuperAdmin),
            "OPS_ADMIN" => Some(Self::OpsAdmin),
            "DISPUTE_MEDIATOR" => Some(Self::DisputeMediator),
            "SUPPORT_VIEWER" => Some(Self::SupportViewer),
            _ => None,
        }
    }
    pub const ALL: [Self; 4] = [
        Self::SuperAdmin,
        Self::OpsAdmin,
        Self::DisputeMediator,
        Self::SupportViewer,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Permission {
    /// Lihat pesanan, pembeli, dan ringkasan (baca).
    ViewOrders,
    ForceCancelOrder,
    DecideDispute,
    /// Approve/reject/suspend toko.
    ManageStores,
    /// Suspend/blacklist pembeli.
    ManageUsers,
    /// Pengaturan global (SUPER saja).
    SettingsWrite,
    /// Kategori dan template WA.
    ManageCatalogMeta,
    ManageAdmins,
    ViewAuditLog,
    ViewNotificationLog,
    /// Kirim ulang notifikasi `FAILED` (Ops dan Super).
    RetryNotification,
    /// Reset strike pengguna (SUPER saja, fraud-reputation).
    ResetStrikes,
    /// Sembunyikan/tampilkan ulasan (SUPER dan OPS) [DERIVED].
    ModerateReviews,
    /// Kelola pengumuman banner (SUPER dan OPS) [ASSUMPTION, admin-console].
    ManageAnnouncements,
    /// Unduh laporan CSV pesanan/toko/pembatalan (SUPER dan OPS).
    ExportReports,
}

impl Permission {
    pub const ALL: [Self; 15] = [
        Self::ViewOrders,
        Self::ForceCancelOrder,
        Self::DecideDispute,
        Self::ManageStores,
        Self::ManageUsers,
        Self::SettingsWrite,
        Self::ManageCatalogMeta,
        Self::ManageAdmins,
        Self::ViewAuditLog,
        Self::ViewNotificationLog,
        Self::RetryNotification,
        Self::ResetStrikes,
        Self::ModerateReviews,
        Self::ManageAnnouncements,
        Self::ExportReports,
    ];
}

/// Matriks FRD §2.2.
pub fn can(role: AdminRole, perm: Permission) -> bool {
    use AdminRole::{DisputeMediator, OpsAdmin, SuperAdmin};
    use Permission::*;
    match perm {
        ViewOrders | ViewNotificationLog => true,
        ForceCancelOrder => matches!(role, OpsAdmin | DisputeMediator | SuperAdmin),
        DecideDispute => matches!(role, DisputeMediator | SuperAdmin),
        ManageStores => matches!(role, OpsAdmin | SuperAdmin),
        ManageUsers => matches!(role, OpsAdmin | DisputeMediator | SuperAdmin),
        SettingsWrite | ManageAdmins | ViewAuditLog | ResetStrikes => matches!(role, SuperAdmin),
        ManageCatalogMeta | RetryNotification | ModerateReviews | ManageAnnouncements
        | ExportReports => {
            matches!(role, OpsAdmin | SuperAdmin)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Matriks FRD §2.2 ditulis ulang secara eksplisit: urutan SUPER, OPS, DISPUTE, SUPPORT.
    #[test]
    fn matrix_matches_frd_2_2_for_every_pair() {
        use Permission::*;
        let expect: [(Permission, [bool; 4]); 15] = [
            (ViewOrders, [true, true, true, true]),
            (ForceCancelOrder, [true, true, true, false]),
            (DecideDispute, [true, false, true, false]),
            (ManageStores, [true, true, false, false]),
            (ManageUsers, [true, true, true, false]),
            (SettingsWrite, [true, false, false, false]),
            (ManageCatalogMeta, [true, true, false, false]),
            (ManageAdmins, [true, false, false, false]),
            (ViewAuditLog, [true, false, false, false]),
            (ViewNotificationLog, [true, true, true, true]),
            (RetryNotification, [true, true, false, false]),
            (ResetStrikes, [true, false, false, false]),
            (ModerateReviews, [true, true, false, false]),
            (ManageAnnouncements, [true, true, false, false]),
            (ExportReports, [true, true, false, false]),
        ];
        assert_eq!(
            expect.len(),
            Permission::ALL.len(),
            "izin baru wajib masuk matriks"
        );
        for (perm, row) in expect {
            for (role, want) in AdminRole::ALL.into_iter().zip(row) {
                assert_eq!(can(role, perm), want, "{role:?} x {perm:?}");
            }
        }
    }

    #[test]
    fn support_viewer_never_writes_and_unknown_role_is_rejected() {
        for p in Permission::ALL {
            if !matches!(p, Permission::ViewOrders | Permission::ViewNotificationLog) {
                assert!(!can(AdminRole::SupportViewer, p), "{p:?}");
            }
        }
        assert_eq!(AdminRole::parse("ROOT"), None);
    }
}
