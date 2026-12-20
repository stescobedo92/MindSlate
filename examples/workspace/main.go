package main

import (
    "fmt"
    "strings"
)

// Collect the notes that still need a review.
type Note struct {
    Title string
    Topic string
    Done  bool
}

func pending(notes []Note) []string {
    var titles []string
    for _, note := range notes {
        if !note.Done {
            titles = append(titles, note.Title)
        }
    }
    return titles
}

func main() {
    notes := []Note{
        {"Build a local index", "Search", true},
        {"Review the outline", "Notes", false},
        {"Check the release", "Desktop", false},
    }
    fmt.Println(strings.Join(pending(notes), " · "))
}
