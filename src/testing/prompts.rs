use std::cell::RefCell;

/// A prompt or message box passed to the
/// [`answer_prompts`](crate::testing::Harness::answer_prompts) handler and recorded by
/// [`Harness::prompts`](crate::testing::Harness::prompts).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PromptInfo {
    /// The text in the dialog's title bar.
    pub title: String,
    /// The prompt heading. Empty for message boxes.
    pub heading: String,
    /// The text below the heading, or the full message for a message box.
    pub text: String,
    /// Button labels in display order. Return one of these from the handler to click that button.
    pub buttons: Vec<String>,
}

type Answer = Box<dyn FnMut(&PromptInfo) -> Option<String>>;

#[derive(Default)]
struct Prompts {
    answer: Option<Answer>,
    history: Vec<PromptInfo>,
}

thread_local! {
    static PROMPTS: RefCell<Option<Prompts>> = const { RefCell::new(None) };
}

pub(super) fn start() {
    PROMPTS.set(Some(Prompts::default()));
}

pub(super) fn answer_with(answer: impl FnMut(&PromptInfo) -> Option<String> + 'static) {
    PROMPTS.with_borrow_mut(|prompts| {
        prompts.get_or_insert_default().answer = Some(Box::new(answer));
    });
}

pub(super) fn history() -> Vec<PromptInfo> {
    PROMPTS.with_borrow(|prompts| prompts.iter().flat_map(|all| all.history.clone()).collect())
}

pub(crate) fn intercepting_prompts() -> bool {
    PROMPTS.with_borrow(Option::is_some)
}

pub(crate) fn answer(prompt: PromptInfo) -> Option<usize> {
    PROMPTS.with_borrow_mut(|prompts| {
        let prompts = prompts.get_or_insert_default();
        let Some(answer) = &mut prompts.answer else {
            panic!("unhandled prompt {prompt:?}");
        };
        let button = answer(&prompt).map(|label| {
            let index = prompt.buttons.iter().position(|button| *button == label);
            index.unwrap_or_else(|| panic!("button {label:?} missing from {prompt:?}"))
        });
        prompts.history.push(prompt);
        button
    })
}
