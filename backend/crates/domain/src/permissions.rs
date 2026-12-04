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
}

impl Permission {
    pub const ALL: [Self; 10] = [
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
        SettingsWrite | ManageAdmins | ViewAuditLog => matches!(role, SuperAdmin),
        ManageCatalogMeta => matches!(role, OpsAdmin | SuperAdmin),
    }
}
