//! A temporary display choice never overrides a different project or an undo.
use eframe::egui;
use os_render::plan::LengthDisplay;

fn id() -> egui::Id {
    egui::Id::new("plan_display_units")
}

pub(crate) fn get(ctx: &egui::Context) -> LengthDisplay {
    ctx.data(|d| d.get_temp(id()).unwrap_or_default())
}

pub(crate) fn sync(ctx: &egui::Context, document: &os_document::Document) {
    let current = (
        document.session_id(),
        document.model().project.length_display(),
    );
    ctx.data_mut(|d| {
        let last = id().with("project");
        if d.get_temp(last) != Some(current) {
            d.insert_temp(last, current);
            d.insert_temp(id(), current.1);
        }
    });
}

pub(crate) fn menu(ui: &mut egui::Ui, editor: &crate::Editor) -> Option<LengthDisplay> {
    let project = editor.document.model().project.length_display();
    let mut apply = None;
    ui.menu_button("Units", |ui| {
        let mut units = get(ui.ctx());
        ui.strong("Plan measurements");
        let choices=[
            (LengthDisplay::Metres, "Metres"),
            (LengthDisplay::Millimetres, "Millimetres"),
            (LengthDisplay::DecimalFeet, "Decimal feet"),
            (LengthDisplay::FeetInches, "Feet and inches (1/16)"),
        ];
        for (choice,label) in choices {
            if ui.selectable_value(&mut units, choice, label).clicked() {
                ui.ctx().data_mut(|d| d.insert_temp(id(), units));
                ui.close();
            }
        }
        ui.separator();
        if let Some((_,label))=choices.iter().find(|(choice,_)| *choice==project) {
            ui.small(format!("Project units · {label}"));
        }
        ui.small("Plain input stays in metres.");
        let changed=units!=project;
        if ui.add_enabled(changed && !editor.plugin_work_pending(),egui::Button::new("Use for project"))
            .on_hover_text("Apply to dimension labels on sheets and save with this project. Undo restores the previous format.").clicked(){
            apply=Some(units);
            ui.close();
        }
        if ui.add_enabled(changed,egui::Button::new("Restore project units")).clicked(){
            ui.ctx().data_mut(|d|d.insert_temp(id(),project));
            ui.close();
        }
    })
    .response
    .on_hover_text("Change plan dimensions and temporary measurements");
    apply
}
