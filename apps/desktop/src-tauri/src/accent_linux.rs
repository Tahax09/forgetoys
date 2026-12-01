// SPDX-License-Identifier: MIT
use super::*;
use gtk::{gdk, glib, prelude::*};
use std::{cell::RefCell, rc::Rc, time::Duration};

thread_local! {
    static ACTIVE: RefCell<Option<gtk::Dialog>> = const { RefCell::new(None) };
}

pub(super) fn open(
    window: Option<&WebviewWindow>,
    group: Group,
    shortcut: bool,
) -> Result<(), Error> {
    if shortcut || !gtk::is_initialized_main_thread() {
        return Err(Error::Unavailable);
    }
    if ACTIVE.with(|slot| slot.borrow().is_some()) {
        return Err(Error::Busy);
    }
    let parent = window
        .and_then(|window| window.gtk_window().ok())
        .ok_or(Error::Unavailable)?;
    if !parent.is_active() {
        return Err(Error::Unavailable);
    }
    let rows = Rc::new(accent::catalog(group));
    let dialog = gtk::Dialog::with_buttons(
        Some("Quick Accent"),
        Some(&parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        &[
            ("Cancel", gtk::ResponseType::Cancel),
            ("Copy Character", gtk::ResponseType::Accept),
        ],
    );
    dialog.set_default_size(350, 320);
    dialog.set_default_response(gtk::ResponseType::Accept);

    let content = dialog.content_area();
    content.set_border_width(12);
    content.set_spacing(8);
    let options = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let base = gtk::ComboBoxText::new();
    for row in &*rows {
        base.append_text(&row.base.to_string());
    }
    base.set_active(Some(0));
    let base_label = gtk::Label::with_mnemonic("_Base letter");
    base_label.set_mnemonic_widget(Some(&base));
    let uppercase = gtk::CheckButton::with_mnemonic("_Uppercase");
    options.pack_start(&base_label, false, false, 0);
    options.pack_start(&base, false, false, 0);
    options.pack_start(&uppercase, false, false, 0);

    let choices = gtk::ListBox::new();
    choices.set_selection_mode(gtk::SelectionMode::Single);
    choices.set_activate_on_single_click(false);
    if let Some(accessible) = choices.accessible() {
        use gtk::atk::prelude::*;
        accessible.set_name("Accent characters");
    }
    let scroll = gtk::ScrolledWindow::new(None::<&gtk::Adjustment>, None::<&gtk::Adjustment>);
    scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroll.set_shadow_type(gtk::ShadowType::In);
    scroll.add(&choices);
    let feedback = gtk::Label::new(None);
    content.pack_start(&options, false, false, 0);
    content.pack_start(&scroll, true, true, 0);
    content.pack_start(&feedback, false, false, 0);

    let weak_base = base.downgrade();
    let weak_uppercase = uppercase.downgrade();
    let weak_choices = choices.downgrade();
    let weak_feedback = feedback.downgrade();
    let variants = Rc::clone(&rows);
    let refresh = move || {
        let (Some(base), Some(uppercase), Some(choices), Some(feedback)) = (
            weak_base.upgrade(),
            weak_uppercase.upgrade(),
            weak_choices.upgrade(),
            weak_feedback.upgrade(),
        ) else {
            return;
        };
        for child in choices.children() {
            choices.remove(&child);
        }
        let Some(index) = base.active() else { return };
        let row = &variants[index as usize];
        let characters = if uppercase.is_active() {
            &row.upper
        } else {
            &row.lower
        };
        for character in characters {
            let label = gtk::Label::new(Some(&character.to_string()));
            label.set_margin_top(5);
            label.set_margin_bottom(5);
            choices.add(&label);
        }
        choices.show_all();
        choices.select_row(choices.row_at_index(0).as_ref());
        feedback.set_text("");
    };
    base.connect_changed({
        let refresh = refresh.clone();
        move |_| refresh()
    });
    uppercase.connect_toggled({
        let refresh = refresh.clone();
        move |_| refresh()
    });
    refresh();

    let weak_dialog = dialog.downgrade();
    choices.connect_row_activated(move |_, _| {
        if let Some(dialog) = weak_dialog.upgrade() {
            dialog.response(gtk::ResponseType::Accept);
        }
    });

    let base_for_copy = base.clone();
    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept {
            if !dialog.is_active() {
                close();
                return;
            }
            let glyph = base_for_copy.active().and_then(|base| {
                let row = choices.selected_row()?;
                let position = usize::try_from(row.index()).ok()?;
                accent::choose(&rows, base as usize, uppercase.is_active(), position)
            });
            let Some(glyph) = glyph else { return };
            if !crate::native::copy_text(&glyph.to_string()) {
                feedback.set_text("Copy failed.");
                return;
            }
        }
        close();
    });

    // This is a window-local handler. Gtk handles navigation and input methods for its controls.
    dialog.connect_key_press_event(|_, event| {
        if event.keyval() == gdk::keys::constants::Escape {
            close();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    dialog.connect_focus_out_event(move |_, _| {
        if !base.is_popup_shown() {
            close();
        }
        glib::Propagation::Proceed
    });

    let timeout = Rc::new(RefCell::new(None));
    let deadline = glib::timeout_add_local_once(Duration::from_secs(30), {
        let timeout = Rc::clone(&timeout);
        move || {
            timeout.borrow_mut().take();
            close();
        }
    });
    *timeout.borrow_mut() = Some(deadline);
    dialog.connect_destroy(move |_| {
        ACTIVE.with(|slot| slot.borrow_mut().take());
        if let Some(timeout) = timeout.borrow_mut().take() {
            timeout.remove();
        }
    });

    ACTIVE.with(|slot| *slot.borrow_mut() = Some(dialog.clone()));
    dialog.show_all();
    dialog.present();
    dialog.child_focus(gtk::DirectionType::TabForward);
    Ok(())
}

pub(super) fn close() {
    if !gtk::is_initialized_main_thread() {
        return;
    }
    let dialog = ACTIVE.with(|slot| slot.borrow_mut().take());
    if let Some(dialog) = dialog {
        // SAFETY: only the owned dialog is destroyed, on its GTK thread. No widget access follows.
        unsafe { dialog.destroy() };
    }
}
