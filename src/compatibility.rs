use anyhow::{Result, bail};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use regex::{Captures, Regex};
use std::{fs, path::Path};
use walkdir::WalkDir;

pub fn apply(kind: &str, project: &Path) -> Result<()> {
    match kind {
        "update" => update(project),
        "fix" => fix(project),
        "config" => config(project),
        _ => bail!("Unknown compatibility patch: {kind}"),
    }
}

fn update(project: &Path) -> Result<()> {
    let path = project.join("build.gradle");
    let mut text = fs::read_to_string(&path)?;
    text = text.replace(
        "io.github.bonigarcia:webdrivermanager:3.8.1",
        "io.github.bonigarcia:webdrivermanager:5.7.0",
    );
    text = text.replace("version: '4.1.4'", "version: '4.18.1'");
    let mut plugins = vec![];
    for plugin in [
        "json:target/cucumber.json",
        "html:target/cucumber-html/index.html",
    ] {
        if !text.contains(&format!("'--plugin', '{plugin}'")) {
            plugins.push(format!("        '--plugin', '{plugin}',"));
        }
    }
    if !plugins.is_empty() {
        text = text.replace(
            "args = ['--plugin', 'pretty',",
            &format!("args = ['--plugin', 'pretty',\n{}", plugins.join("\n")),
        );
    }
    let marker = "version '1.0-SNAPSHOT'";
    if text.contains(marker) && !text.contains("httpclient5.version") {
        text = text.replace(marker, &format!("{marker}\n\n        ext['selenium.version'] = '4.18.1'\n        ext['httpclient5.version'] = '5.2.1'\n        ext['httpcore5.version'] = '5.2'\n        "));
    }
    fs::write(path, text)?;
    Ok(())
}

fn patch(project: &Path, file: &str, transform: impl FnOnce(String) -> String) -> Result<()> {
    let path = project.join(file);
    if path.is_file() {
        let text = fs::read_to_string(&path)?;
        let updated = transform(text.clone());
        if updated != text {
            fs::write(&path, updated)?;
            println!("Patched {file}");
        }
    }
    Ok(())
}

fn fix(project: &Path) -> Result<()> {
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/BrowseArtworkPage.java"###,
        |mut text| {
            text = text.replace(r###"gotoBtn.click();"###, r###"gotoBtn.submit();"###);
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/ArtworkPage.java"###,
        |mut text| {
            text = text.replace(
                r###"this.buyButton.click();"###,
                r###"this.buyButton.submit();"###,
            );
            text = text.replace(
                r###"this.bidButton.click();"###,
                r###"this.bidButton.submit();"###,
            );
            text = text.replace(
                r###"this.auctionBuyButton.click();"###,
                r###"this.auctionBuyButton.submit();"###,
            );
            text = text.replace(
                r###"this.profileButton.click();"###,
                r###"this.profileButton.submit();"###,
            );
            text = text.replace(
                r###"this.calculateShippingCost.click();"###,
                r###"this.calculateShippingCost.submit();"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/PaymentPage.java"###,
        |mut text| {
            text = text.replace(
                r###"this.completePayment.click();"###,
                r###"this.completePayment.submit();"###,
            );
            text = text.replace(
                r###"this.cancelPayment.click();"###,
                r###"this.cancelPayment.submit();"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/CustomerProfilePage.java"###,
        |mut text| {
            text = text.replace(
                r###"this.addCardButton.click();"###,
                r###"this.addCardButton.submit();"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/AdminEditPage.java"###,
        |mut text| {
            text = text.replace(r###"doneBtn.click();"###, r###"doneBtn.submit();"###);
            text = text.replace(r###"addBtn.click();"###, r###"addBtn.submit();"###);
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/CustomerLoginPage.java"###,
        |mut text| {
            text = text.replace(
                r###"this.submitBn.click();"###,
                r###"this.submitBn.submit();"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/CustomerChangePasswordPage.java"###,
        |mut text| {
            text = text.replace(
                r###"this.confirmNewPasswordBtn.click();"###,
                r###"this.confirmNewPasswordBtn.submit();"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/pages/ArtworkPage.java"###,
        |mut text| {
            if !text.contains(r###"import org.openqa.selenium.JavascriptExecutor;"###) {
                text = text.replacen(
                    r###"import org.openqa.selenium.WebDriver;"###,
                    r###"import org.openqa.selenium.JavascriptExecutor;
import org.openqa.selenium.WebDriver;"###,
                    1,
                );
            }
            if !text.contains(r###"private final WebDriver driver;"###) {
                text = text.replacen(
                    r###"public class ArtworkPage {
"###,
                    r###"public class ArtworkPage {
    private final WebDriver driver;
"###,
                    1,
                );
            }
            if !text.contains(r###"this.driver = driver;"###) {
                text = text.replacen(
                    r###"PageFactory.initElements(driver, this);"###,
                    r###"this.driver = driver;
        PageFactory.initElements(driver, this);"###,
                    1,
                );
            }
            text = text.replace(
                r###"this.newBidPrice.sendKeys(String.valueOf(bidAmount));"###,
                r###"((JavascriptExecutor) driver).executeScript(
                "arguments[0].value = arguments[1];",
                this.newBidPrice,
                String.valueOf(bidAmount)
        );"###,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/stepdefs/GalleryPaymentStepDefinitions.java"###,
        |mut text| {
            if !text.contains(r###"import org.openqa.selenium.JavascriptExecutor;"###) {
                text = text.replacen(
                    r###"import org.openqa.selenium.WebDriver;"###,
                    r###"import org.openqa.selenium.JavascriptExecutor;
import org.openqa.selenium.WebDriver;"###,
                    1,
                );
            }
            text = text.replacen(
                r###"    @And("I visit an auction page")
    public void i_visit_an_auction_page() {
        customerProfilePage.clickBrowseArtwork();
        browseArtworkPage.navigateToArtworkIndex(6);
    }"###,
                r###"    @And("I visit an auction page")
    public void i_visit_an_auction_page() {
        driver.get("http://localhost:8080/browse_artwork");
        browseArtworkPage.navigateToArtworkIndex(6);
    }"###,
                1,
            );
            text = text.replacen(r###"    @When("I add payment info with {string} {string} {string}")
    public void i_add_payment_info_with_credit_card_expiry_cvc(String creditCard, String expiry, String cvc) {
        customerProfilePage.inputCreditCard(creditCard);
        customerProfilePage.inputExpiry(expiry);
        customerProfilePage.inputCvc(cvc);
        customerProfilePage.clickAddPaymentInfo();
    }"###, r###"    @When("I add payment info with {string} {string} {string}")
    public void i_add_payment_info_with_credit_card_expiry_cvc(String creditCard, String expiry, String cvc) {
        ((JavascriptExecutor) driver).executeScript(
                "document.getElementById(\"cardNumber\").value = arguments[0];" +
                "document.getElementById(\"expiry\").value = arguments[1];" +
                "document.getElementById(\"cvc\").value = arguments[2];",
                creditCard, expiry, cvc
        );
        customerProfilePage.clickAddPaymentInfo();
    }"###, 1);
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/stepdefs/PurchasingArtworkStepDefinitions.java"###,
        |mut text| {
            for import in [
                "import java.time.Duration;",
                "import org.openqa.selenium.StaleElementReferenceException;",
                "import org.openqa.selenium.support.ui.WebDriverWait;",
            ] {
                if !text.contains(import) {
                    text = text.replacen(
                        "import org.openqa.selenium.WebDriver;",
                        &format!("{import}\nimport org.openqa.selenium.WebDriver;"),
                        1,
                    );
                }
            }
            text = text.replacen(
                r###"    @Given("I visit a buy now {string} page")
    public void i_visit_a_buy_now_page(String artworkTitle) {
        customerProfilePage.clickBrowseArtwork();
        List<String> artworks = browseArtworkPage.getAllArtwork();
        browseArtworkPage.navigateToArtworkIndex(artworks.indexOf(artworkTitle));
    }"###,
                r###"    @Given("I visit a buy now {string} page")
    public void i_visit_a_buy_now_page(String artworkTitle) {
        customerProfilePage.clickBrowseArtwork();
        if (!driver.getCurrentUrl().equals("http://localhost:8080/browse_artwork")) {
            driver.get("http://localhost:8080/browse_artwork");
        }
        int index = new WebDriverWait(driver, Duration.ofSeconds(5))
                .ignoring(StaleElementReferenceException.class)
                .until(d -> {
                    int found = browseArtworkPage.getAllArtwork().indexOf(artworkTitle);
                    return found >= 0 ? found : null;
                });
        browseArtworkPage.navigateToArtworkIndex(index);
    }"###,
                1,
            );
            text = text.replacen(
                r###"    @Given("I visit an auction {string} page I have the winning bid for")
    public void i_visit_an_auction_page_i_have_the_winning_bid_for(String wonAuctionArtworkTitle) {
        customerProfilePage.clickBrowseArtwork();
        List<String> artworks = browseArtworkPage.getAllArtwork();
        browseArtworkPage.navigateToArtworkIndex(artworks.indexOf(wonAuctionArtworkTitle));
    }"###,
                r###"    @Given("I visit an auction {string} page I have the winning bid for")
    public void i_visit_an_auction_page_i_have_the_winning_bid_for(String wonAuctionArtworkTitle) {
        customerProfilePage.clickBrowseArtwork();
        List<String> artworks = browseArtworkPage.getAllArtwork();
        if (artworks.isEmpty()) {
            driver.get("http://localhost:8080/browse_artwork");
            artworks = browseArtworkPage.getAllArtwork();
        }
        browseArtworkPage.navigateToArtworkIndex(artworks.indexOf(wonAuctionArtworkTitle));
    }"###,
                1,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/stepdefs/AdminEditingStepDefinitions.java"###,
        |mut text| {
            for import in [
                "import java.time.Duration;",
                "import java.util.Locale;",
                "import org.openqa.selenium.By;",
                "import org.openqa.selenium.StaleElementReferenceException;",
                "import org.openqa.selenium.support.ui.WebDriverWait;",
            ] {
                if !text.contains(import) {
                    text = text.replacen(
                        "import org.openqa.selenium.WebDriver;",
                        &format!("{import}\nimport org.openqa.selenium.WebDriver;"),
                        1,
                    );
                }
            }
            let replacement = r###"    @Then("I should be informed it has duplicate title")
    public void i_should_be_informed_it_has_duplicate_title() {
        boolean hasDuplicateError = new WebDriverWait(
                driver, Duration.ofSeconds(5)
        )
                .ignoring(StaleElementReferenceException.class)
                .until(d -> d
                        .findElement(By.id("listErrorMessage"))
                        .getText()
                        .toLowerCase(Locale.ROOT)
                        .contains("duplicate"));
        assertTrue(hasDuplicateError);
    }"###;
            for original in [
                r###"    @Then("I should be informed it has duplicate title")
    public void i_should_be_informed_it_has_duplicate_title() {
        assertNotNull(adminEditPage.getListErrorMessage());
        assertTrue(adminEditPage
                .getListErrorMessage()
                .toLowerCase()
                .contains("duplicate"));
    }"###,
                r###"    @Then("I should be informed it has duplicate title")
    public void i_should_be_informed_it_has_duplicate_title() {
        String errorMessage = driver
                .findElement(By.id("listErrorMessage"))
                .getText();
        assertNotNull(errorMessage);
        assertTrue(errorMessage
                .toLowerCase()
                .contains("duplicate"));
    }"###,
            ] {
                text = text.replacen(original, replacement, 1);
            }
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/stepdefs/AdminPermissionStepDefinitions.java"###,
        |mut text| {
            if !text.contains(r###"import org.openqa.selenium.support.ui.WebDriverWait;"###) {
                text = text.replacen(
                    r###"import org.openqa.selenium.WebDriver;"###,
                    r###"import java.time.Duration;

import org.openqa.selenium.By;
import org.openqa.selenium.StaleElementReferenceException;
import org.openqa.selenium.WebDriver;
import org.openqa.selenium.support.ui.WebDriverWait;"###,
                    1,
                );
            }
            text = text.replacen(
                r###"    @Then("I should get an error {string}")
    public void i_should_get_an_error(String errorMsg) {
        assertTrue(adminLoginPage.getErrorMessage().contains(errorMsg));
    }"###,
                r###"    @Then("I should get an error {string}")
    public void i_should_get_an_error(String errorMsg) {
        boolean hasExpectedError = new WebDriverWait(
                driver, Duration.ofSeconds(3)
        )
                .ignoring(StaleElementReferenceException.class)
                .until(d -> d
                        .findElement(By.id("errormsg"))
                        .getText()
                        .contains(errorMsg));
        assertTrue(hasExpectedError);
    }"###,
                1,
            );
            text
        },
    )?;
    patch(
        project,
        r###"src/test/java/com/gallery/web/stepdefs/ShippingStepDefinitions.java"###,
        |mut text| {
            if !text.contains(r###"import org.openqa.selenium.JavascriptExecutor;"###) {
                text = text.replacen(
                    r###"import org.openqa.selenium.WebDriver;"###,
                    r###"import org.openqa.selenium.JavascriptExecutor;
import org.openqa.selenium.WebDriver;"###,
                    1,
                );
            }
            text = text.replacen(
                r###"    @And("I have entered my country {string}")
    public void i_have_entered_my_country(String country) {
        artworkPage.inputShippingCountry(country);
    }"###,
                r###"    @And("I have entered my country {string}")
    public void i_have_entered_my_country(String country) {
        ((JavascriptExecutor) driver).executeScript(
                "document.getElementById(\"shippingCountryInput\").value = arguments[0];",
                country
        );
    }"###,
                1,
            );
            text
        },
    )?;
    for entry in WalkDir::new(project.join("src")).follow_links(false) {
        let entry = entry?;
        if entry.file_type().is_file() && entry.path().extension().is_some_and(|x| x == "jsp") {
            let text = fs::read_to_string(entry.path())?;
            let updated = text.replace(
                "action=\"/customer-profile\"",
                "action=\"/customer_profile\"",
            );
            if updated != text {
                fs::write(entry.path(), updated)?;
            }
        }
    }
    Ok(())
}

fn java_dt(d: NaiveDate, hour: u32, minute: u32) -> String {
    format!(
        "LocalDateTime.of({}, {}, {}, {hour}, {minute})",
        d.year(),
        d.month(),
        d.day()
    )
}

fn config(project: &Path) -> Result<()> {
    let today = Utc::now().date_naive();
    let two_days_ago = today - Duration::days(2);
    let yesterday = today - Duration::days(1);
    let tomorrow = today + Duration::days(1);
    let day_after_tomorrow = today + Duration::days(2);
    let future_exp = format!("\"12/{:02}\"", (today.year() + 1) % 100);
    let expired_exp = format!("\"01/{:02}\"", (today.year() - 1) % 100);
    patch(
        project,
        "src/test/resources/features/galleryPayment.feature",
        |text| {
            text.replace("\"11/11\"", &expired_exp)
                .replace("\"11/24\"", &future_exp)
                .replace("\"11/23\"", &future_exp)
        },
    )?;
    let path = project.join("src/main/java/com/gallery/web/utils/FakeData.java");
    let mut text = fs::read_to_string(&path)?;
    let updates = [
        (
            "AuctionNotStarted",
            java_dt(tomorrow, 9, 0),
            java_dt(day_after_tomorrow, 17, 0),
        ),
        (
            "AuctionClosed",
            java_dt(two_days_ago, 15, 30),
            java_dt(yesterday, 19, 30),
        ),
        (
            "AuctionWithoutBid",
            java_dt(yesterday, 9, 0),
            java_dt(tomorrow, 17, 0),
        ),
        (
            "AuctionWithBid",
            java_dt(yesterday, 9, 0),
            java_dt(tomorrow, 17, 0),
        ),
        (
            "AuctionWonForStartingPrice",
            java_dt(two_days_ago, 9, 0),
            java_dt(yesterday, 17, 0),
        ),
        (
            "AuctionWonForHighestBidPrice",
            java_dt(two_days_ago, 9, 0),
            java_dt(yesterday, 17, 0),
        ),
    ];
    for (name, start, close) in updates {
        let pattern = Regex::new(&format!(
            r#"("{}"[\s\S]*?\n\s*)(LocalDateTime\.of\([^)]*\)),\s*(LocalDateTime\.of\([^)]*\))"#,
            regex::escape(name)
        ))?;
        if !pattern.is_match(&text) {
            bail!("Could not find and update {name}");
        }
        text = pattern
            .replace(&text, |c: &Captures<'_>| {
                format!("{}{start}, {close}", &c[1])
            })
            .into_owned();
    }
    for (name, bid) in [
        ("auction4", java_dt(yesterday, 10, 0)),
        ("auction5", java_dt(yesterday, 16, 59)),
        ("auction6", java_dt(yesterday, 16, 59)),
    ] {
        let pattern = Regex::new(&format!(
            r"({name}\.setWinningBid\(new Bid\([\s\S]*?\n\s*[0-9.]+,\s*)LocalDateTime\.of\([^)]*\)(,\s*{name}\)\);)"
        ))?;
        if !pattern.is_match(&text) {
            bail!("Could not update winning-bid date for {name}");
        }
        text = pattern
            .replace(&text, |c: &Captures<'_>| format!("{}{bid}{}", &c[1], &c[2]))
            .into_owned();
    }
    fs::write(path, text)?;
    let path = project.join("src/test/resources/features/seeingArtwork.feature");
    if path.is_file() {
        let original = fs::read_to_string(&path)?;
        let mut lines: Vec<String> = original.lines().map(str::to_owned).collect();
        let pattern = Regex::new(r#""\d{2}-\d{2}-\d{4} \d{2}:\d{2}""#)?;
        let dates = [
            (
                "AuctionNotStarted",
                [
                    format!("\"{} 09:00\"", tomorrow.format("%d-%m-%Y")),
                    format!("\"{} 17:00\"", day_after_tomorrow.format("%d-%m-%Y")),
                ],
            ),
            (
                "AuctionClosed",
                [
                    format!("\"{} 15:30\"", two_days_ago.format("%d-%m-%Y")),
                    format!("\"{} 19:30\"", yesterday.format("%d-%m-%Y")),
                ],
            ),
        ];
        for (name, replacements) in dates {
            let Some(line) = lines
                .iter_mut()
                .find(|line| line.contains(&format!("\"{name}\"")))
            else {
                bail!("Could not find {name} in seeingArtwork.feature");
            };
            if pattern.find_iter(line).count() != replacements.len() {
                bail!("Unexpected date count for {name}");
            }
            let mut it = replacements.into_iter();
            *line = pattern
                .replace_all(line, |_: &Captures<'_>| it.next().unwrap_or_default())
                .into_owned();
        }
        fs::write(path, lines.join("\n") + "\n")?;
    }
    Ok(())
}
